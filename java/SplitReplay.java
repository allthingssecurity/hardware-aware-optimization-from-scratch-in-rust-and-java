// run: java --add-modules jdk.incubator.vector java/SplitReplay.java code/day.txt
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.concurrent.atomic.AtomicLongArray;

/**
 * Chapter 6: Tom's scan replay (ScanReplay, chapter 5) with the parse split across threads,
 * as brisk's `--threads` does. The day is cut into one piece a thread, each ending at a line
 * end; each thread copies its piece, finds its commas and line ends sixteen bytes at a time
 * (ScanReplay's scan), parses its lines into a store of its own, and counts its ticks, quotes and trades in an AtomicLongArray
 * that another thread could read while the replay runs. Then chapter 4's pass runs over the
 * stores in the day's order. The workers' counts sit side by side (3 longs a worker, 24 bytes),
 * padded (16 longs, 128 bytes, a worker), or in local variables added once at the end; all
 * of them 128 bytes past the array's start, where its length is (see at()). The
 * same digest as every replay. NaiveReplay (beside this file) and the same code on one thread
 * are the controls.
 *
 *   java --add-modules jdk.incubator.vector java/SplitReplay.java code/day.txt
 *
 * (from the book's folder; a second argument sets the threads, 4 by default).
 */
public class SplitReplay {
    enum Layout {
        SIDE_BY_SIDE("counters side by side", 3), PADDED("counters padded", 16),
        LOCAL("counted locally", 16);

        final String name;
        final int stride;

        Layout(String name, int stride) {
            this.name = name;
            this.stride = stride;
        }
    }

    /**
     * ScanReplay.load on a copy of the piece d[from, to), counting each tick at counts[at...]
     * as it is stored (or in local variables, added once at the end).
     */
    static FlatReplay.Store piece(byte[] d, int from, int to, AtomicLongArray counts, int at,
            Layout layout) {
        byte[] p = Arrays.copyOfRange(d, from, to);
        int[] seps = new int[p.length / 4 + 64];
        int count = ScanReplay.sepsVector(p, seps);
        String s = new String(p, StandardCharsets.ISO_8859_1);
        FlatReplay.Store store = new FlatReplay.Store(count / 6 + 1);
        long ticks = 0, trades = 0;
        int k = 0, i = 0;
        while (i < p.length) {
            if (p[i] == '#' || p[i] == '\n') {
                while (k < count && p[seps[k]] != '\n') k++;
                i = k < count ? seps[k++] + 1 : p.length;
                continue;
            }
            if (k + 4 >= count) throw new IllegalArgumentException("bad line at byte " + (from + i));
            int c1 = seps[k], c2 = seps[k + 1], c3 = seps[k + 2], c4 = seps[k + 3];
            int c5 = seps[k + 4];
            int end = k + 5 < count ? seps[k + 5] : p.length;
            int dot = c5 - 2;
            if (p[c1] != ',' || p[c2] != ',' || p[c3] != ',' || p[c4] != ',' || p[c5] != ','
                    || (end < p.length && p[end] != '\n') || p[dot] != '.' || c4 != c3 + 2) {
                throw new IllegalArgumentException("bad line: " + s.substring(i, end));
            }
            int t = c1 + 1;
            long secs = (Long.parseLong(s, t, t + 2, 10) * 60
                    + Long.parseLong(s, t + 3, t + 5, 10)) * 60
                    + Long.parseLong(s, t + 6, t + 8, 10);
            int price = Integer.parseInt(s, c4 + 1, dot, 10) * 10
                    + Integer.parseInt(s, dot + 1, c5, 10);
            byte side = p[c3 + 1];
            store.add(Integer.parseInt(s, i, c1, 10),
                    secs * 1_000_000_000L + Long.parseLong(s, t + 9, c2, 10),
                    LookupReplay.symbol(s, c2 + 1, c3), side, price,
                    Integer.parseInt(s, c5 + 1, end, 10));
            if (layout == Layout.LOCAL) {
                ticks++;
                if (side == 'T') trades++;
            } else {
                counts.getAndIncrement(at);
                counts.getAndIncrement(side == 'T' ? at + 2 : at + 1);
            }
            k += 6;
            i = end + 1;
        }
        if (layout == Layout.LOCAL) {
            counts.addAndGet(at, ticks);
            counts.addAndGet(at + 1, ticks - trades);
            counts.addAndGet(at + 2, trades);
        }
        return store;
    }

    /**
     * Where worker k's three counts start in the array: past its first 16 longs (128 bytes),
     * because every add reads the array's length, which sits in its first bytes.
     */
    static int at(int k, Layout layout) {
        return 16 + k * layout.stride;
    }

    /** An array for `threads` workers' counts. */
    static AtomicLongArray counts(int threads) {
        return new AtomicLongArray(16 + 16 * threads);
    }

    /** Where piece k of n ends: about k/n of the way, moved on to just after a line end. */
    static int cut(byte[] d, int k, int n) {
        if (k == n) return d.length;
        int c = (int) ((long) d.length * k / n);
        while (c > 0 && c < d.length && d[c - 1] != '\n') c++;
        return c;
    }

    /** The split replay: the pieces on `threads` threads, then the pass, in the day's order. */
    static LookupReplay.Ledger replay(byte[] day, int threads, Layout layout, AtomicLongArray counts) {
        FlatReplay.Store[] stores = new FlatReplay.Store[threads];
        Thread[] workers = new Thread[threads];
        RuntimeException[] failed = new RuntimeException[1];
        for (int w = 0; w < threads; w++) {
            int k = w, from = cut(day, w, threads), to = cut(day, w + 1, threads);
            workers[w] = new Thread(() -> {
                try {
                    stores[k] = piece(day, from, to, counts, at(k, layout), layout);
                } catch (RuntimeException e) {
                    failed[0] = e;
                }
            });
            workers[w].start();
        }
        for (Thread t : workers) {
            try {
                t.join();
            } catch (InterruptedException e) {
                throw new IllegalStateException(e);
            }
        }
        if (failed[0] != null) throw failed[0];
        LookupReplay.Ledger l = new LookupReplay.Ledger();
        for (FlatReplay.Store st : stores) {
            for (int i = 0; i < st.n; i++) l.apply(st.sym[i], st.side[i], st.price[i], st.qty[i]);
        }
        return l;
    }

    public static void main(String[] args) throws Exception {
        if (args.length < 1 || args.length > 2) {
            System.err.println("usage: java --add-modules jdk.incubator.vector"
                    + " java/SplitReplay.java FILE [THREADS] (a text file from brisk gen --text)");
            System.exit(1);
        }
        int threads = args.length == 2 ? Integer.parseInt(args[1]) : 4;
        if (threads < 1 || threads > 8) throw new IllegalArgumentException("1 to 8 threads");
        if (System.getProperty("brisk.warmup") == null && System.getenv("BRISK_WARMUP") == null) {
            System.setProperty("brisk.warmup", "20");
        }
        byte[] day = Files.readAllBytes(Path.of(args[0]));
        int n = (int) NaiveReplay.countTicks(day);
        System.out.println(Bench.jvm());
        // the naive replay first, in a JVM that has run nothing else (warstories-ch05.md)
        System.out.println(Bench.run("naive replay", n, () -> NaiveReplay.replay(day).ticks));
        System.out.println("digest " + ScanReplay.digest(NaiveReplay.replay(day)) + " (naive)");
        for (Layout layout : Layout.values()) {
            AtomicLongArray counts = counts(threads);
            String d = ScanReplay.digest(replay(day, threads, layout, counts).summary());
            System.out.println("digest " + d + " (" + threads + " threads, " + layout.name + ")");
            if (layout == Layout.PADDED) {
                for (int w = 0; w < threads; w++) {
                    int at = at(w, layout);
                    System.out.printf("worker %d: %,d ticks, %,d quotes, %,d trades%n", w + 1,
                            counts.get(at), counts.get(at + 1), counts.get(at + 2));
                }
            }
        }
        // the control: the same code with one worker, timed in this JVM before the others (a
        // parser timed after another parser ran slower: warstories-ch06.md)
        System.out.println(Bench.run("1 thread, counters padded", n,
                () -> replay(day, 1, Layout.PADDED, counts(1)).ticks));
        for (Layout layout : Layout.values()) {
            System.out.println(Bench.run(threads + " threads, " + layout.name, n,
                    () -> replay(day, threads, layout, counts(threads)).ticks));
        }
    }
}
