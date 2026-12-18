// run: java --add-modules jdk.incubator.vector java/RingReplay.java code/day.txt
import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;

/**
 * Chapter 7: Tom's ring replay, brisk's `--rings` in Java. The day is cut into slices of about
 * 16 KiB, dealt round four lanes like cards: lane 0 is the main thread, which parses its own
 * slices (three quarters of a helper's size) and keeps the book for every tick; lanes 1 to 3 are
 * helper threads, each joined to the main thread by a ring of its own. A helper parses each of
 * its slices with ScanReplay's sixteen-byte scan and SplitReplay's field parse, and puts each
 * tick in its ring as one long (side, instrument, price, quantity), then END. The main thread
 * reads the lanes in turn, so the ticks reach the book in the day's order. With "mine 0" the
 * main thread parses nothing and only keeps the book. The ring is RingQueue's: a long[] of 1024
 * slots, its two counters 128 bytes apart, published with
 * setRelease and read with getAcquire, every 64 items. The same digest as every replay; chapter
 * 6's SplitReplay with 3 and 4 threads is timed first, as the controls.
 *
 *   java --add-modules jdk.incubator.vector java/RingReplay.java code/day.txt
 *
 * (from the book's folder).
 */
public class RingReplay {
    static final VarHandle LONGS = MethodHandles.arrayElementVarHandle(long[].class);
    static final int SLOTS = 1024, MASK = SLOTS - 1, HEAD = 16, TAIL = 32, BATCH = 64;
    static final int SLICE = 16 * 1024, HELPERS = 3, LANES = HELPERS + 1;
    static final long END = -1, BAD = -2;

    /** One ring between one helper and the main thread: the slots and the two counters. */
    static final class Ring {
        final long[] slots = new long[SLOTS];
        final long[] counters = new long[48];
        volatile boolean closed;
        /** The producer's count of "full", for after the run (its thread has been joined). */
        long full;
    }

    /** The helper's end, made on the helper's thread: its own counts, apart from the main's. */
    static final class Producer {
        final Ring r;
        long tail, published, head, full;

        Producer(Ring r) {
            this.r = r;
        }

        /** One item; false if the consumer has gone. */
        boolean push(long x) {
            if (tail - head == SLOTS) {
                full++;
                publish();
                while (tail - (head = (long) LONGS.getAcquire(r.counters, HEAD)) == SLOTS) {
                    if (r.closed) return false;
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
        }
    }

    /** The main thread's end of one ring. */
    static final class Consumer {
        final Ring r;
        long head, published, tail, empty;

        Consumer(Ring r) {
            this.r = r;
        }

        /** The next item (a helper always ends a slice with END, or BAD). */
        long pop() {
            if (head == tail) {
                LONGS.setRelease(r.counters, HEAD, head);
                published = head;
                tail = (long) LONGS.getAcquire(r.counters, TAIL);
                if (tail == head) {
                    empty++;
                    while ((tail = (long) LONGS.getAcquire(r.counters, TAIL)) == head) { }
                }
            }
            long x = r.slots[(int) head & MASK];
            head++;
            if (head - published >= BATCH) {
                LONGS.setRelease(r.counters, HEAD, head);
                published = head;
            }
            return x;
        }
    }

    static long pack(byte side, int sym, int price, int qty) {
        return (side & 0xff) | (long) sym << 8 | (long) price << 16 | (long) qty << 40;
    }

    /**
     * SplitReplay.piece's parse of d[from, to), with no store: each tick goes to `out` as one
     * long. Returns a checksum of the fields the book does not use (so the JIT keeps their
     * parse); throws on a bad line.
     */
    static long parse(byte[] d, int from, int to, int[] seps, Producer p, LookupReplay.Ledger l) {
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
            if (k + 4 >= count) {
                throw new IllegalArgumentException("bad line at byte " + (from + i));
            }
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
            if (side != 'B' && side != 'A' && side != 'T') {
                throw new IllegalArgumentException("side " + (char) side + " is not B, A or T");
            }
            int sym = LookupReplay.symbol(s, c2 + 1, c3);
            int qty = Integer.parseInt(s, c5 + 1, end, 10);
            if (p == null) l.apply(sym, side, price, qty);
            else if (!p.push(pack(side, sym, price, qty))) return check;
            k += 6;
            i = end + 1;
        }
        return check;
    }

    /** Where each slice starts: lane 0's are mine × SLICE bytes, the others' SLICE. */
    static int[] deal(byte[] d, double mine) {
        int[] cuts = new int[d.length / (SLICE / 2) + 8];
        int n = 0, start = 0;
        cuts[0] = 0;
        while (start < d.length) {
            int size = n % LANES == 0 ? (int) (SLICE * mine) : SLICE;
            int c = Math.min(d.length, start + size);
            while (c > start && c < d.length && d[c - 1] != '\n') c++;
            cuts[++n] = c;
            start = c;
        }
        return java.util.Arrays.copyOf(cuts, n + 1);
    }

    static void apply(LookupReplay.Ledger l, long x) {
        l.apply((int) (x >>> 8) & 0xff, (byte) x, (int) (x >>> 16) & 0xffffff, (int) (x >>> 40));
    }

    /** The ring replay; the main thread's slices are `mine` times a helper's (0: none). */
    static LookupReplay.Ledger replay(byte[] day, double mine) {
        int[] cuts = deal(day, mine);
        int slices = cuts.length - 1;
        Ring[] rings = new Ring[HELPERS];
        Thread[] helpers = new Thread[HELPERS];
        for (int h = 0; h < HELPERS; h++) {
            Ring ring = rings[h] = new Ring();
            int lane = h + 1;
            helpers[h] = new Thread(() -> {
                Producer r = new Producer(ring);
                int[] seps = new int[SLICE / 4 + 64];
                long check = 0;
                for (int j = lane; j < slices; j += LANES) {
                    try {
                        check += parse(day, cuts[j], cuts[j + 1], seps, r, null);
                    } catch (RuntimeException e) {
                        r.push(BAD);
                        r.publish();
                        return;
                    }
                    if (!r.push(END)) return;
                    r.publish();
                }
                ring.full = r.full;
                Bench.consume(check);
            });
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
                    check += parse(day, cuts[j], cuts[j + 1], seps, null, l);
                    continue;
                }
                Consumer r = from[j % LANES - 1];
                for (long x = r.pop(); x != END; x = r.pop()) {
                    if (x == BAD) throw new IllegalArgumentException("a bad line in slice " + j);
                    apply(l, x);
                }
            }
        } finally {
            for (Ring r : rings) r.closed = true;
            for (Thread t : helpers) {
                try {
                    t.join();
                } catch (InterruptedException e) {
                    throw new IllegalStateException(e);
                }
            }
        }
        Bench.consume(check);
        lastFull = lastEmpty = 0;
        for (int h = 0; h < HELPERS; h++) {
            lastFull += rings[h].full;
            lastEmpty += from[h].empty;
        }
        return l;
    }

    /** The last replay's waits: helpers that found their ring full, the main thread empty. */
    static long lastFull, lastEmpty;

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            System.err.println("usage: java --add-modules jdk.incubator.vector"
                    + " java/RingReplay.java FILE (a text file from brisk gen --text)");
            System.exit(1);
        }
        if (System.getProperty("brisk.warmup") == null && System.getenv("BRISK_WARMUP") == null) {
            System.setProperty("brisk.warmup", "20");
        }
        byte[] day = Files.readAllBytes(Path.of(args[0]));
        int n = (int) NaiveReplay.countTicks(day);
        System.out.println(Bench.jvm());
        // the naive replay first, in a JVM that has run nothing else (warstories-ch05.md)
        System.out.println(Bench.run("naive replay", n, () -> NaiveReplay.replay(day).ticks));
        System.out.println("digest " + ScanReplay.digest(NaiveReplay.replay(day)) + " (naive)");
        System.out.println("digest " + ScanReplay.digest(SplitReplay.replay(day, 4,
                SplitReplay.Layout.PADDED, SplitReplay.counts(4)).summary()) + " (4 threads)");
        for (double mine : new double[] {0, 0.75}) {
            System.out.println("digest " + ScanReplay.digest(replay(day, mine).summary())
                    + " (rings, mine " + mine + ")");
        }
        for (int t : new int[] {3, 4}) {
            System.out.println(Bench.run(t + " threads, counters padded", n,
                    () -> SplitReplay.replay(day, t, SplitReplay.Layout.PADDED,
                            SplitReplay.counts(t)).ticks));
        }
        for (double mine : new double[] {0, 0.75}) {
            String name = mine == 0 ? "rings, mine 0" : "rings, mine " + mine;
            System.out.println(Bench.run(name, n, () -> replay(day, mine).ticks));
            System.out.printf("  last run: the helpers found their ring full %d times,"
                    + " the main thread found one empty %d times%n", lastFull, lastEmpty);
        }
    }
}
