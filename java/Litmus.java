// run: java java/Litmus.java
import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;

/**
 * Chapter 7: Tom's hand-off test, brisk's ch07_litmus in Java. One thread writes k into DATA
 * and then k into FLAG, for k = 1 to N; another reads FLAG and then DATA until FLAG is N, and
 * counts the reads where DATA was older than FLAG. DATA and FLAG are two elements of one long[],
 * 256 bytes apart, reached through a VarHandle that says how each access is ordered. Four runs:
 * the FLAG store opaque or release, the FLAG load opaque or acquire. DATA is always opaque.
 *
 *   java java/Litmus.java            (from the book's folder; a first argument sets N)
 *
 * Opaque is Java's Relaxed: the access happens, whole, but promises nothing about the order of
 * other variables. A plain field read in the reader's loop could be read once and kept in a
 * register by the JIT, and the loop would never end, so the test uses opaque, not plain.
 */
public class Litmus {
    static final VarHandle LONGS = MethodHandles.arrayElementVarHandle(long[].class);
    /** DATA at element 16, FLAG at element 48: 32 longs, 256 bytes, apart. */
    static final int DATA = 16, FLAG = 48;
    static final long[] CELLS = new long[64];

    static void writer(long n, boolean release) {
        for (long k = 1; k <= n; k++) {
            LONGS.setOpaque(CELLS, DATA, k);
            if (release) LONGS.setRelease(CELLS, FLAG, k);
            else LONGS.setOpaque(CELLS, FLAG, k);
        }
    }

    /** Returns {reads, reads where DATA was older than FLAG}. */
    static long[] reader(long n, boolean acquire) {
        long reads = 0, older = 0;
        while (true) {
            long f = acquire ? (long) LONGS.getAcquire(CELLS, FLAG)
                    : (long) LONGS.getOpaque(CELLS, FLAG);
            long d = (long) LONGS.getOpaque(CELLS, DATA);
            reads++;
            if (d < f) older++;
            if (f == n) return new long[] {reads, older};
        }
    }

    static long[] run(long n, boolean release, boolean acquire) throws InterruptedException {
        LONGS.setVolatile(CELLS, DATA, 0L);
        LONGS.setVolatile(CELLS, FLAG, 0L);
        long[][] out = new long[1][];
        Thread r = new Thread(() -> out[0] = reader(n, acquire));
        Thread w = new Thread(() -> writer(n, release));
        r.start();
        w.start();
        w.join();
        r.join();
        return out[0];
    }

    public static void main(String[] args) throws InterruptedException {
        long n = args.length > 0 ? Long.parseLong(args[0]) : 10_000_000L;
        System.out.println(Bench.jvm());
        System.out.printf("%,d hand-offs a run; each run is one writer and one reader%n", n);
        // warm-up: let the JIT compile both loops before the runs we print
        for (int i = 0; i < 3; i++) {
            run(1_000_000, false, false);
            run(1_000_000, true, true);
        }
        String[] names = {"store opaque, load opaque", "store release, load opaque",
            "store opaque, load acquire", "store release, load acquire"};
        boolean[][] modes = {{false, false}, {true, false}, {false, true}, {true, true}};
        for (int i = 0; i < 4; i++) {
            long[] r = run(n, modes[i][0], modes[i][1]);
            System.out.printf("%s: %,d reads, %,d saw FLAG ahead of DATA (%.4f %%)%n", names[i],
                    r[0], r[1], 100.0 * r[1] / Math.max(1, r[0]));
        }
    }
}
