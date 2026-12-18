// run: java --add-modules jdk.incubator.vector java/OwnerReplay.java code/day.txt
import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.lang.management.ManagementFactory;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.locks.LockSupport;
import java.util.function.LongSupplier;

/**
 * Chapter 8: Tom's owner replay, brisk's `--owner` in Java. RingReplay's deal and rings, with one
 * owner for the book: each helper keeps the statistics of its own trades in a ledger of its own
 * and puts only quotes in its ring; the main thread keeps the book and the crossed count, and adds
 * the helpers' statistics in at the end. Both ends of each ring wait with one strategy: "loop"
 * (read again at once, as RingReplay does), "spin" (Thread.onSpinWait between reads), "yield"
 * (100 spins, then Thread.yield) or "park" (LockSupport.park; whoever publishes unparks the other
 * end). Each line ends with the cores the JVM kept busy over the timed runs. RingReplay's replay
 * is timed first, as the control.
 *
 *   java --add-modules jdk.incubator.vector java/OwnerReplay.java code/day.txt
 *   taskpolicy -b java --add-modules jdk.incubator.vector java/OwnerReplay.java code/day.txt
 *
 * (from the book's folder; the second as background work, on the E cores).
 */
public class OwnerReplay {
    static final VarHandle LONGS = MethodHandles.arrayElementVarHandle(long[].class);
    static final int SLOTS = 1024, MASK = SLOTS - 1, HEAD = 16, TAIL = 32, BATCH = 64;
    static final int SLICE = RingReplay.SLICE, HELPERS = 3, LANES = HELPERS + 1;
    static final long END = -1, BAD = -2;
    static final double MINE = 0.75;

    enum Wait { LOOP, SPIN, YIELD, PARK }

    /** One step of a wait; `reads` is the steps so far. */
    static void pause(Wait w, int reads) {
        switch (w) {
            case LOOP -> { }
            case SPIN -> Thread.onSpinWait();
            case YIELD -> {
                if (reads < 100) Thread.onSpinWait();
                else Thread.yield();
            }
            case PARK -> LockSupport.park();
        }
    }

    /** One ring: the slots, the two counters 128 bytes apart, and each end's thread. */
    static final class Ring {
        final long[] slots = new long[SLOTS];
        final long[] counters = new long[48];
        volatile boolean closed;
        final Wait wait;
        Thread producer, consumer;

        Ring(Wait wait) {
            this.wait = wait;
        }

        void wake(Thread t) {
            if (wait == Wait.PARK) LockSupport.unpark(t);
        }
    }

    /** A helper's end. */
    static final class Producer {
        final Ring r;
        long tail, published, head;

        Producer(Ring r) {
            this.r = r;
        }

        boolean push(long x) {
            if (tail - head == SLOTS) {
                publish();
                for (int reads = 0; ; reads++) {
                    head = (long) LONGS.getAcquire(r.counters, HEAD);
                    if (tail - head < SLOTS) break;
                    if (r.closed) return false;
                    pause(r.wait, reads);
                }
            }
            r.slots[(int) tail & MASK] = x;
            tail++;
            if (tail - published >= BATCH) publish();
            return true;
        }

        void publish() {
            LONGS.setRelease(r.counters, TAIL, tail);
            published = tail;
            r.wake(r.consumer);
        }
    }

    /** The main thread's end. */
    static final class Consumer {
        final Ring r;
        long head, published, tail;

        Consumer(Ring r) {
            this.r = r;
        }

        long pop() {
            if (head == tail) {
                publish();
                for (int reads = 0; ; reads++) {
                    tail = (long) LONGS.getAcquire(r.counters, TAIL);
                    if (tail != head) break;
                    pause(r.wait, reads);
                }
            }
            long x = r.slots[(int) head & MASK];
            head++;
            if (head - published >= BATCH) publish();
            return x;
        }

        void publish() {
            LONGS.setRelease(r.counters, HEAD, head);
            published = head;
            r.wake(r.producer);
        }
    }

    /**
     * RingReplay.parse, with the trades kept: each quote goes to `out` as one long, each trade
     * into `stats`. Returns a checksum of the fields nothing uses; throws on a bad line.
     */
    static long parse(byte[] d, int from, int to, int[] seps, Producer out,
            LookupReplay.Ledger stats) {
        byte[] b = java.util.Arrays.copyOfRange(d, from, to);
        if (seps.length < b.length / 4 + 64) seps = new int[b.length / 4 + 64];
        int count = ScanReplay.sepsVector(b, seps);
        String s = new String(b, StandardCharsets.ISO_8859_1);
        int k = 0, i = 0;
        long check = 0;
        while (i < b.length) {
            if (b[i] == '#' || b[i] == '\n') {
                while (k < count && b[seps[k]] != '\n') k++;
                i = k < count ? seps[k++] + 1 : b.length;
                continue;
            }
            if (k + 4 >= count) throw new IllegalArgumentException("bad line at byte " + (from + i));
            int c1 = seps[k], c2 = seps[k + 1], c3 = seps[k + 2], c4 = seps[k + 3];
            int c5 = seps[k + 4];
            int end = k + 5 < count ? seps[k + 5] : b.length;
            int dot = c5 - 2;
            if (b[c1] != ',' || b[c2] != ',' || b[c3] != ',' || b[c4] != ',' || b[c5] != ','
                    || (end < b.length && b[end] != '\n') || b[dot] != '.' || c4 != c3 + 2) {
                throw new IllegalArgumentException("bad line: " + s.substring(i, end));
            }
            int t = c1 + 1;
            long secs = (Long.parseLong(s, t, t + 2, 10) * 60
                    + Long.parseLong(s, t + 3, t + 5, 10)) * 60
                    + Long.parseLong(s, t + 6, t + 8, 10);
            check += secs * 1_000_000_000L + Long.parseLong(s, t + 9, c2, 10)
                    + Integer.parseInt(s, i, c1, 10);
            int price = Integer.parseInt(s, c4 + 1, dot, 10) * 10
                    + Integer.parseInt(s, dot + 1, c5, 10);
            byte side = b[c3 + 1];
            int sym = LookupReplay.symbol(s, c2 + 1, c3);
            int qty = Integer.parseInt(s, c5 + 1, end, 10);
            if (side == 'T') {
                stats.apply(sym, side, price, qty);
            } else if (side == 'B' || side == 'A') {
                if (!out.push(RingReplay.pack(side, sym, price, qty))) return check;
            } else {
                throw new IllegalArgumentException("side " + (char) side + " is not B, A or T");
            }
            k += 6;
            i = end + 1;
        }
        return check;
    }

    /** Add a helper's trade statistics into the main ledger: the order does not matter. */
    static void merge(LookupReplay.Ledger l, LookupReplay.Ledger h) {
        l.ticks += h.ticks;
        for (int k = 0; k < 8; k++) {
            if (h.trades[k] == 0) continue;
            if (l.trades[k] == 0 || h.low[k] < l.low[k]) l.low[k] = h.low[k];
            l.high[k] = Math.max(l.high[k], h.high[k]);
            l.trades[k] += h.trades[k];
            l.volume[k] += h.volume[k];
            l.notional[k] += h.notional[k];
        }
    }

    static LookupReplay.Ledger replay(byte[] day, double mine, Wait wait) {
        int[] cuts = RingReplay.deal(day, mine);
        int slices = cuts.length - 1;
        Ring[] rings = new Ring[HELPERS];
        Thread[] helpers = new Thread[HELPERS];
        LookupReplay.Ledger[] stats = new LookupReplay.Ledger[HELPERS];
        boolean[] failed = new boolean[HELPERS];
        for (int h = 0; h < HELPERS; h++) {
            Ring ring = rings[h] = new Ring(wait);
            ring.consumer = Thread.currentThread();
            int lane = h + 1, me = h;
            helpers[h] = new Thread(() -> {
                Producer r = new Producer(ring);
                LookupReplay.Ledger own = new LookupReplay.Ledger();
                int[] seps = new int[SLICE / 4 + 64];
                long check = 0;
                for (int j = lane; j < slices; j += LANES) {
                    try {
                        check += parse(day, cuts[j], cuts[j + 1], seps, r, own);
                    } catch (RuntimeException e) {
                        failed[me] = true;
                        r.push(BAD);
                        r.publish();
                        return;
                    }
                    if (!r.push(END)) return;
                    r.publish();
                }
                stats[me] = own;
                Bench.consume(check);
            });
            ring.producer = helpers[h];
            helpers[h].start();
        }
        LookupReplay.Ledger l = new LookupReplay.Ledger();
        Consumer[] from = new Consumer[HELPERS];
        for (int h = 0; h < HELPERS; h++) from[h] = new Consumer(rings[h]);
        int[] seps = new int[SLICE / 4 + 64];
        long check = 0;
        try {
            for (int j = 0; j < slices; j++) {
                if (j % LANES == 0) {
                    check += RingReplay.parse(day, cuts[j], cuts[j + 1], seps, null, l);
                    continue;
                }
                Consumer r = from[j % LANES - 1];
                for (long x = r.pop(); x != END; x = r.pop()) {
                    if (x == BAD) throw new IllegalArgumentException("a bad line in slice " + j);
                    RingReplay.apply(l, x);
                }
            }
        } finally {
            for (Ring r : rings) {
                r.closed = true;
                LockSupport.unpark(r.producer);
            }
            for (Thread t : helpers) {
                try {
                    t.join();
                } catch (InterruptedException e) {
                    throw new IllegalStateException(e);
                }
            }
        }
        Bench.consume(check);
        for (LookupReplay.Ledger h : stats) merge(l, h);
        return l;
    }

    static final com.sun.management.OperatingSystemMXBean OS =
            (com.sun.management.OperatingSystemMXBean) ManagementFactory.getOperatingSystemMXBean();

    /**
     * Bench.run, then the cores busy: the process's CPU time over the wall time while `work` runs
     * again and again for 200 ms, long enough that the JIT's own threads, busy for a moment now
     * and then, hardly count.
     */
    static String busy(String name, long n, LongSupplier work) {
        Bench.Report r = Bench.run(name, n, work);
        long c0 = OS.getProcessCpuTime(), t0 = System.nanoTime(), t;
        do {
            Bench.consume(work.getAsLong());
        } while ((t = System.nanoTime()) - t0 < 200_000_000L);
        double cores = (OS.getProcessCpuTime() - c0) / (double) (t - t0);
        return String.format("%s%n  %.2f cores busy", r, cores);
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            System.err.println("usage: java --add-modules jdk.incubator.vector"
                    + " java/OwnerReplay.java FILE (a text file from brisk gen --text)");
            System.exit(1);
        }
        if (System.getProperty("brisk.warmup") == null && System.getenv("BRISK_WARMUP") == null) {
            System.setProperty("brisk.warmup", "20");
        }
        byte[] day = Files.readAllBytes(Path.of(args[0]));
        int n = (int) NaiveReplay.countTicks(day);
        System.out.println(Bench.jvm());
        // the naive replay first, in a JVM that has run nothing else (warstories-ch05.md)
        System.out.println(busy("naive replay", n, () -> NaiveReplay.replay(day).ticks));
        System.out.println("digest " + ScanReplay.digest(NaiveReplay.replay(day)) + " (naive)");
        System.out.println("digest " + ScanReplay.digest(RingReplay.replay(day, MINE).summary())
                + " (rings, mine " + MINE + ")");
        for (Wait w : Wait.values()) {
            System.out.println("digest " + ScanReplay.digest(replay(day, MINE, w).summary())
                    + " (one owner, " + w.name().toLowerCase() + ")");
        }
        System.out.println(busy("4 threads, counters padded", n,
                () -> SplitReplay.replay(day, 4, SplitReplay.Layout.PADDED,
                        SplitReplay.counts(4)).ticks));
        System.out.println(busy("rings, mine " + MINE, n, () -> RingReplay.replay(day, MINE).ticks));
        for (Wait w : Wait.values()) {
            String name = "one owner, " + w.name().toLowerCase();
            System.out.println(busy(name, n, () -> replay(day, MINE, w).ticks));
        }
    }
}
