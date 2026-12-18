import java.lang.management.ManagementFactory;
import java.util.Arrays;
import java.util.function.LongSupplier;

/**
 * The book's Java bench harness: the same recipe as brisk's Rust one (warm
 * up, then 7 timed runs, the median with the fastest and slowest), plus the
 * bytes the running thread allocated, from the JVM's own exact counter.
 *
 * Not a program: every program in java/ uses it, and `java java/X.java`
 * finds it here by itself (the source launcher compiles the other files of
 * the program's folder when the program names one of their classes; JDK 22
 * and later). No build tool, no JMH, no JOL.
 *
 *   Bench.Report r = Bench.run("sum long[]", a.length, () -> sum(a));
 *   System.out.println(r);
 *
 * Runs: 7, or -Dbrisk.runs=N, or BRISK_RUNS. Warm-up: 5 runs, or
 * -Dbrisk.warmup=N, or BRISK_WARMUP (the JIT compiles a method only after
 * it has run a while: a cold first run measures the interpreter).
 */
final class Bench {
    private Bench() {}

    static final int RUNS = setting("brisk.runs", "BRISK_RUNS", 7);
    static final int WARMUP = setting("brisk.warmup", "BRISK_WARMUP", 5);

    private static int setting(String prop, String env, int dflt) {
        String v = System.getProperty(prop, System.getenv(env));
        try {
            return v == null ? dflt : Math.max(0, Integer.parseInt(v.trim()));
        } catch (NumberFormatException e) {
            return dflt;
        }
    }

    /** Results land here, so the JIT cannot prove the work is unused. */
    static volatile long sink;

    /** Keep a value alive (Java's black_box): fold it into the sink. */
    static void consume(long v) {
        sink ^= v;
    }

    private static final com.sun.management.ThreadMXBean THREADS =
            (com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean();

    /** Bytes this thread has allocated since it started (exact, HotSpot). */
    static long allocatedBytes() {
        return THREADS.getCurrentThreadAllocatedBytes();
    }

    /** What one benchmark measured. */
    record Report(String name, long ops, double[] nsPerOp, double bytesPerOp) {
        double median() {
            double[] v = sorted();
            int n = v.length;
            return n % 2 == 1 ? v[n / 2] : (v[n / 2 - 1] + v[n / 2]) / 2;
        }

        double min() { return sorted()[0]; }

        double max() { return sorted()[nsPerOp.length - 1]; }

        double opsPerSecond() { return 1e9 / median(); }

        private double[] sorted() {
            double[] v = nsPerOp.clone();
            Arrays.sort(v);
            return v;
        }

        @Override
        public String toString() {
            return String.format("%s: %s ns/op (min %s, max %s, %d runs), %s bytes allocated/op",
                    name, fmt(median()), fmt(min()), fmt(max()), nsPerOp.length, fmt(bytesPerOp));
        }
    }

    /** The same digits as brisk's Rust reports: 0.257, 3.47, 41.2, 512. */
    static String fmt(double x) {
        if (x < 1) return String.format("%.3f", x);
        if (x < 10) return String.format("%.2f", x);
        if (x < 100) return String.format("%.1f", x);
        return String.format("%.0f", x);
    }

    /**
     * Run `work` WARMUP times untimed, then RUNS times timed. `ops` is the
     * number of operations one call does; each call's result is consumed.
     */
    static Report run(String name, long ops, LongSupplier work) {
        for (int i = 0; i < WARMUP; i++) consume(work.getAsLong());
        int runs = Math.max(1, RUNS);
        double[] ns = new double[runs];
        long bytes = 0;
        for (int i = 0; i < runs; i++) {
            long b0 = allocatedBytes();
            long t0 = System.nanoTime();
            consume(work.getAsLong());
            long t1 = System.nanoTime();
            bytes += allocatedBytes() - b0;
            ns[i] = (t1 - t0) / (double) Math.max(1, ops);
        }
        return new Report(name, ops, ns, bytes / (double) runs / Math.max(1, ops));
    }

    /** One line about the JVM, for the top of a program's output. */
    static String jvm() {
        return System.getProperty("java.vm.name") + " " + System.getProperty("java.version")
                + ", flags " + ManagementFactory.getRuntimeMXBean().getInputArguments();
    }
}
