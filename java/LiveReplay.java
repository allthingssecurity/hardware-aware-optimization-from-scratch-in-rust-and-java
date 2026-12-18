// run: java java/LiveReplay.java code/day.txt
import java.lang.management.ManagementFactory;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;

/**
 * Chapter 9: Tom's live replay, brisk's `live` in Java. A parser thread releases the day's ticks
 * on a schedule, one due every 1,000 ns, parses each line as it comes and puts the tick in a ring
 * (RingQueue's ring: 1,024 slots, the counters 128 bytes apart); the main thread, the book's one
 * owner, takes each tick, applies it, and records how long it waited since it was due, in a
 * histogram of 32 buckets to each power of two (brisk's latency.rs). Both ends spin when they
 * wait. Three ways: published every 64, as chapters 7 and 8 do; published also whenever the
 * parser is about to wait for the feed; and that with chapter 1's parser, which allocates a
 * String, an array of fields and a Tick for every tick, instead of Tom's scan, which allocates
 * nothing. Each way: 3 warm-up runs, then 7 runs, all their ticks in one histogram. Run it with
 * each collector, the same heap for both, and the collector's log:
 *
 *   java -XX:+UseG1GC -Xmx512m -Xlog:gc java/LiveReplay.java code/day.txt
 *   java -XX:+UseZGC -Xmx512m -Xlog:gc java/LiveReplay.java code/day.txt
 *
 * (from the book's folder). The last line of each way gives the JVM's uptime over its timed runs,
 * to set beside the times in the log.
 */
public class LiveReplay {
    /** Counts of nanoseconds in buckets: 32 to each power of two, as brisk's Histogram. */
    static final class Histogram {
        static final int SUB_BITS = 5, BUCKETS = (64 - SUB_BITS + 1) << SUB_BITS;
        final long[] counts = new long[BUCKETS];
        long n, total, max;

        static int bucket(long v) {
            int top = 63 - Long.numberOfLeadingZeros(v | 1);
            int shift = Math.max(top, SUB_BITS) - SUB_BITS;
            return (shift << SUB_BITS) + (int) (v >>> shift);
        }

        /** The largest value bucket i holds. */
        static long top(int i) {
            if (i < 2 << SUB_BITS) return i;
            int shift = (i >> SUB_BITS) - 1;
            long low = (long) (i - (shift << SUB_BITS)) << shift;
            return low + (1L << shift) - 1;
        }

        void record(long v) {
            counts[bucket(v)]++;
            n++;
            total += v;
            if (v > max) max = v;
        }

        void merge(Histogram o) {
            for (int i = 0; i < BUCKETS; i++) counts[i] += o.counts[i];
            n += o.n;
            total += o.total;
            max = Math.max(max, o.max);
        }

        /** The value p % of the values are at or below: the bucket of rank ceil(n × p / 100). */
        long percentile(double p) {
            long rank = Math.max(1, Math.min(n, (long) Math.ceil(n * p / 100)));
            long seen = 0;
            for (int i = 0; i < BUCKETS; i++) {
                seen += counts[i];
                if (seen >= rank) return Math.min(top(i), max);
            }
            return max;
        }
    }

    /** brisk's way of printing a time: 125 ns, 33.79 µs, 2.505 ms. */
    static String ns(double v) {
        if (v < 1e3) return String.format("%.0f ns", v);
        if (v < 1e6) return String.format("%.2f µs", v / 1e3);
        return String.format("%.3f ms", v / 1e6);
    }


    static final int SLOTS = RingQueue.SLOTS, MASK = RingQueue.MASK, BATCH = 64;
    static final long END = -1, BAD = -2;

    /** The parser's end of the ring (RingReplay's producer): publishes every 64, or when asked. */
    static final class Producer {
        final RingQueue.Ring r;
        long tail, published, head;
        volatile boolean closed;

        Producer(RingQueue.Ring r) {
            this.r = r;
        }

        void push(long x) {
            while (tail - head == SLOTS) {
                publish();
                head = r.read(RingQueue.HEAD);
            }
            r.slots[(int) tail & MASK] = x;
            tail++;
            if (tail - published >= BATCH) publish();
        }

        void publish() {
            if (published == tail) return;
            r.publish(RingQueue.TAIL, tail);
            published = tail;
        }
    }

    /** The owner's end: reads every item in order, waiting (spinning) when the ring is empty. */
    static final class Consumer {
        final RingQueue.Ring r;
        long head, published, tail;

        Consumer(RingQueue.Ring r) {
            this.r = r;
        }

        long pop() {
            if (head == tail) {
                r.publish(RingQueue.HEAD, head);
                published = head;
                while ((tail = r.read(RingQueue.TAIL)) == head) Thread.onSpinWait();
            }
            long x = r.slots[(int) head & MASK];
            head++;
            if (head - published >= BATCH) {
                r.publish(RingQueue.HEAD, head);
                published = head;
            }
            return x;
        }
    }

    /** A tick in one long: side, instrument, price, quantity (RingReplay's packing). */
    static long pack(byte side, int sym, int price, int qty) {
        return (side & 0xff) | (long) sym << 8 | (long) price << 16 | (long) qty << 40;
    }

    static void apply(LookupReplay.Ledger l, long x) {
        l.apply((int) (x >>> 8) & 0xff, (byte) x, (int) (x >>> 16) & 0xffffff, (int) (x >>> 40));
    }

    static final long EVERY = 1_000, START = 1_000_000;
    static final int RUNS = Bench.RUNS, WARMUP = 3;

    /** Where each tick's line starts; the last entry is the day's end. */
    static int[] lines(byte[] d) {
        int[] at = new int[d.length / 16 + 2];
        int n = 0, start = 0;
        for (int i = 0; i < d.length; i++) {
            if (d[i] != '\n') continue;
            if (i > start && d[start] != '#') at[n++] = start;
            start = i + 1;
        }
        at[n] = d.length;
        return java.util.Arrays.copyOf(at, n + 1);
    }

    /** Tom's scan of one line, from its bytes: no String, no object, nothing allocated. */
    static long scan(byte[] b, int i, int end) {
        while (b[i] != ',') i++;
        i++;
        while (b[i] != ',') i++;
        int from = ++i;
        while (b[i] != ',') i++;
        int sym = b[from] - 'A';
        if (sym < 0 || sym >= 8 || i - from != 4) throw new IllegalArgumentException("symbol at byte " + from);
        byte side = b[++i];
        if (side != 'B' && side != 'A' && side != 'T') throw new IllegalArgumentException("side at byte " + i);
        i += 2;
        int price = 0;
        while (b[i] != '.') price = price * 10 + (b[i++] - '0');
        price = price * 10 + (b[++i] - '0');
        i += 2;
        int qty = 0;
        while (i < end && b[i] != '\n') qty = qty * 10 + (b[i++] - '0');
        return pack(side, sym, price, qty);
    }

    /** Chapter 1's parser: a String for the line, an array of fields, a Tick record. */
    static long naive(byte[] b, int i, int end) {
        NaiveReplay.Tick t = NaiveReplay.parse(new String(b, i, end - i - 1, StandardCharsets.ISO_8859_1));
        return pack((byte) t.side(), t.symbol().charAt(0) - 'A', (int) t.price(), (int) t.qty());
    }

    /** One way of playing the day. */
    record Way(String name, boolean atOnce, boolean naive) {}

    /** What one run left: the book's ledger, the ticks' times, the parser's bytes. */
    record Run(LookupReplay.Ledger ledger, Histogram times, long bytes) {}

    static Run run(byte[] day, int[] at, Way way) throws InterruptedException {
        RingQueue.Ring ring = new RingQueue.Ring(false);
        int n = at.length - 1;
        long[] bytes = new long[1];
        long t0 = System.nanoTime() + START;
        RuntimeException[] bad = new RuntimeException[1];
        Thread parser = new Thread(() -> {
            Producer p = new Producer(ring);
            long b0 = Bench.allocatedBytes();
            try {
                for (int i = 0; i < n; i++) {
                    long due = t0 + i * EVERY;
                    if (way.atOnce() && System.nanoTime() < due) p.publish();
                    while (System.nanoTime() < due) Thread.onSpinWait();
                    p.push(way.naive() ? naive(day, at[i], at[i + 1]) : scan(day, at[i], at[i + 1]));
                }
                p.push(END);
            } catch (RuntimeException e) {
                bad[0] = e;
                p.push(BAD);
            }
            p.publish();
            bytes[0] = Bench.allocatedBytes() - b0;
        });
        parser.start();
        Consumer c = new Consumer(ring);
        LookupReplay.Ledger ledger = new LookupReplay.Ledger();
        Histogram times = new Histogram();
        long i = 0;
        for (long x = c.pop(); x != END && x != BAD; x = c.pop()) {
            apply(ledger, x);
            times.record(Math.max(0, System.nanoTime() - (t0 + i * EVERY)));
            i++;
        }
        parser.join();
        if (bad[0] != null) throw bad[0];
        if (i != n) throw new IllegalStateException(i + " of " + n + " ticks reached the book");
        return new Run(ledger, times, bytes[0]);
    }

    static double uptime() {
        return ManagementFactory.getRuntimeMXBean().getUptime() / 1e3;
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            System.err.println("usage: java java/LiveReplay.java FILE (a text file from brisk gen --text)");
            System.exit(1);
        }
        byte[] day = Files.readAllBytes(Path.of(args[0]));
        int[] at = lines(day);
        System.out.println(Bench.jvm());
        System.out.printf("%,d ticks, one due every %,d ns; each line: %d runs after %d warm-up runs,"
                + " all their ticks in one histogram%n", at.length - 1, EVERY, RUNS, WARMUP);
        Way[] ways = {new Way("published every 64, scan", false, false),
                new Way("published at once, scan", true, false),
                new Way("published at once, naive parse", true, true)};
        for (Way way : ways) {
            Histogram all = new Histogram();
            StringBuilder p999 = new StringBuilder(), worst = new StringBuilder();
            Run last = null;
            double from = 0;
            for (int r = 0; r < WARMUP + RUNS; r++) {
                if (r == WARMUP) from = uptime();
                last = run(day, at, way);
                if (r < WARMUP) continue;
                all.merge(last.times());
                p999.append(' ').append(ns(last.times().percentile(99.9)));
                worst.append(' ').append(ns(last.times().max));
            }
            System.out.println("digest " + FlatReplay.hex(NaiveReplay.digest(last.ledger().summary())) + " ("
                    + way.name() + ")");
            System.out.printf("%s: p50 %s, p99 %s, p99.9 %s, max %s, mean %s (%,d ticks)%n", way.name(),
                    ns(all.percentile(50)), ns(all.percentile(99)), ns(all.percentile(99.9)), ns(all.max),
                    ns((double) all.total / all.n), all.n);
            System.out.println("  p99.9 of each run:" + p999);
            System.out.println("  max of each run:" + worst);
            System.out.printf("  timed runs from %.2f s to %.2f s; the parser allocated %.0f bytes a tick%n",
                    from, uptime(), last.bytes() / (double) (at.length - 1));
        }
    }
}
