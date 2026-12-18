// run: java java/Waits.java
import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.lang.management.ManagementFactory;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.locks.LockSupport;

/**
 * Chapter 8: Tom's version of ch08_wait. Two threads pass a count back and forth through two
 * sequences (two longs 256 bytes apart in one array, written with setRelease and read with
 * getAcquire), each waiting for the other's with one of three strategies: spin
 * (Thread.onSpinWait), yield (100 spins, then Thread.yield), or park (LockSupport.park, woken by
 * LockSupport.unpark). Back to back, then one message every 50 µs with the sender asleep in
 * between. Each line: the time of one round trip and the cores the JVM kept busy over the
 * timed runs.
 *
 *   java java/Waits.java                     (from the book's folder)
 *   taskpolicy -b java java/Waits.java       (the same, as background work: the E cores)
 *
 * The JIT turns Thread.onSpinWait into the instruction -XX:OnSpinWaitInst names (on an Arm
 * Mac with JDK 25, "yield").
 */
public class Waits {
    static final VarHandle LONGS = MethodHandles.arrayElementVarHandle(long[].class);
    static final int PING = 16, PONG = 48;
    static final long BACK = 200_000, BACK_PARK = 20_000, RARE = 2_000, GAP_NS = 50_000;

    enum Wait { SPIN, YIELD, PARK }

    /** Wait until seq[at] reaches want. */
    static void until(long[] seq, int at, long want, Wait w) {
        int reads = 0;
        while ((long) LONGS.getAcquire(seq, at) < want) {
            switch (w) {
                case SPIN -> Thread.onSpinWait();
                case YIELD -> {
                    if (reads++ < 100) Thread.onSpinWait();
                    else Thread.yield();
                }
                case PARK -> LockSupport.park();
            }
        }
    }

    /** n round trips; with a gap, the sum of A's own timings of each round trip, in ns. */
    static long pingPong(long n, Wait w, boolean gap) throws InterruptedException {
        long[] seq = new long[64];
        Thread[] a = new Thread[1];
        long[] total = new long[1];
        Thread b = new Thread(() -> {
            for (long i = 1; i <= n; i++) {
                until(seq, PING, i, w);
                LONGS.setRelease(seq, PONG, i);
                if (w == Wait.PARK) LockSupport.unpark(a[0]);
            }
        });
        a[0] = new Thread(() -> {
            long sum = 0;
            for (long i = 1; i <= n; i++) {
                if (gap) sleep();
                long t = System.nanoTime();
                LONGS.setRelease(seq, PING, i);
                if (w == Wait.PARK) LockSupport.unpark(b);
                until(seq, PONG, i, w);
                sum += System.nanoTime() - t;
            }
            total[0] = sum;
        });
        b.start();
        a[0].start();
        a[0].join();
        b.join();
        return total[0];
    }

    /** The gap: Thread.sleep, which an unpark meant for the wait cannot cut short. */
    static void sleep() {
        try {
            Thread.sleep(java.time.Duration.ofNanos(GAP_NS));
        } catch (InterruptedException e) {
            throw new IllegalStateException(e);
        }
    }

    static final com.sun.management.OperatingSystemMXBean OS =
            (com.sun.management.OperatingSystemMXBean) ManagementFactory.getOperatingSystemMXBean();

    static long run(long n, Wait w, boolean gap) {
        try {
            return pingPong(n, w, gap);
        } catch (InterruptedException e) {
            throw new IllegalStateException(e);
        }
    }

    public static void main(String[] args) throws Exception {
        System.out.println(Bench.jvm());
        System.out.println("round trips a run: " + BACK + " back to back (" + BACK_PARK
                + " for park), " + RARE + " with one message every " + GAP_NS / 1000 + " µs");
        for (boolean gap : new boolean[] {false, true}) {
            for (Wait w : Wait.values()) {
                long n = gap ? RARE : w == Wait.PARK ? BACK_PARK : BACK;
                String name = w.name().toLowerCase() + (gap ? ", one every 50 µs" : ", back to back");
                List<Double> rt = new ArrayList<>();
                long[] at = new long[2];
                Bench.Report r = Bench.run(name, n, () -> {
                    if (rt.size() == Bench.WARMUP) {
                        at[0] = OS.getProcessCpuTime();
                        at[1] = System.nanoTime();
                    }
                    long s = run(n, w, gap);
                    rt.add(s / (double) n);
                    return s;
                });
                double cores = (OS.getProcessCpuTime() - at[0]) / (double) (System.nanoTime() - at[1]);
                if (gap) {
                    double[] v = rt.subList(rt.size() - r.nsPerOp().length, rt.size()).stream()
                            .mapToDouble(Double::doubleValue).toArray();
                    r = new Bench.Report(name, n, v, r.bytesPerOp());
                }
                System.out.printf("%s: %s ns a round trip (min %s, max %s, %d runs), %.2f cores busy%n",
                        name, Bench.fmt(r.median()), Bench.fmt(r.min()), Bench.fmt(r.max()),
                        r.nsPerOp().length, cores);
            }
        }
    }
}
