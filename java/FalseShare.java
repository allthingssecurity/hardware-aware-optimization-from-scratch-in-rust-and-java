// run: java --add-exports java.base/jdk.internal.vm.annotation=ALL-UNNAMED java/FalseShare.java
// and: java --add-exports java.base/jdk.internal.vm.annotation=ALL-UNNAMED -XX:-RestrictContended java/FalseShare.java
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicLongArray;
import java.util.function.Supplier;
import jdk.internal.vm.annotation.Contended;

/**
 * Chapter 6: two threads, each adding 1 to a counter of its own, N times. The two counters
 * are plain long fields of one object; two slots of one AtomicLongArray, 8 or 128 bytes apart;
 * two AtomicLongs made one after the other (where they land is up to the JVM); two AtomicLongs
 * padded by hand; or two AtomicLongs marked @Contended. One operation is one add by each
 * thread; the bytes each counter object takes come from the JVM's allocated-bytes counter.
 *
 * @Contended lives in a package the JDK does not export, so the program needs
 * --add-exports to compile at all; and HotSpot ignores the annotation outside the JDK's own
 * classes unless it is run with -XX:-RestrictContended (from the book's folder):
 *
 *   java --add-exports java.base/jdk.internal.vm.annotation=ALL-UNNAMED java/FalseShare.java
 *   java --add-exports java.base/jdk.internal.vm.annotation=ALL-UNNAMED -XX:-RestrictContended java/FalseShare.java
 */
public class FalseShare {
    static final long N = 10_000_000L;

    /** Two plain fields of one object: 8 bytes apart. */
    static final class Plain {
        long a, b;
    }

    /** An AtomicLong with 15 longs after its value: 120 bytes no other counter can use. */
    static final class Hand extends AtomicLong {
        long p1, p2, p3, p4, p5, p6, p7, p8, p9, p10, p11, p12, p13, p14, p15;
    }

    /** An AtomicLong that HotSpot pads on both sides, when it is allowed to. */
    @Contended
    static final class Marked extends AtomicLong {}

    /**
     * Run a and b on two new threads, and wait for both to finish. Each thread waits until both
     * have started, so the two loops run at the same time (a thread can take a while to start
     * on a busy machine, and one that finished first would share its line with nobody).
     */
    static void both(Runnable a, Runnable b) {
        CountDownLatch ready = new CountDownLatch(2);
        Runnable[] jobs = {a, b};
        Thread[] ts = new Thread[2];
        for (int i = 0; i < 2; i++) {
            Runnable job = jobs[i];
            ts[i] = new Thread(() -> {
                ready.countDown();
                try {
                    ready.await();
                } catch (InterruptedException e) {
                    throw new IllegalStateException(e);
                }
                job.run();
            });
            ts[i].start();
        }
        try {
            for (Thread t : ts) t.join();
        } catch (InterruptedException e) {
            throw new IllegalStateException(e);
        }
    }

    static Bench.Report atomics(String name, Supplier<AtomicLong> make) {
        return Bench.run(name, N, () -> {
            AtomicLong x = make.get(), y = make.get();
            both(() -> { for (long k = 0; k < N; k++) x.getAndIncrement(); },
                 () -> { for (long k = 0; k < N; k++) y.getAndIncrement(); });
            check(x.get() + y.get());
            return x.get() + y.get();
        });
    }

    /**
     * Two slots of one array, `apart` bytes apart. Both start 128 bytes in: every add reads the
     * array's length (its index check), and the length sits in the array's first bytes.
     */
    static Bench.Report slots(int apart) {
        int i = 16, j = 16 + apart / 8;
        return Bench.run("AtomicLongArray, " + apart + " bytes apart", N, () -> {
            AtomicLongArray c = new AtomicLongArray(j + 1);
            both(() -> { for (long k = 0; k < N; k++) c.getAndIncrement(i); },
                 () -> { for (long k = 0; k < N; k++) c.getAndIncrement(j); });
            check(c.get(i) + c.get(j));
            return c.get(i) + c.get(j);
        });
    }

    static void check(long sum) {
        if (sum != 2 * N) throw new IllegalStateException("an add was lost: " + sum);
    }

    /** The bytes one object takes, from the allocated-bytes counter over a million. */
    static long bytesEach(Supplier<Object> make) {
        Object[] keep = new Object[1_000_000];
        for (int i = 0; i < keep.length; i++) keep[i] = make.get();
        long b0 = Bench.allocatedBytes();
        for (int i = 0; i < keep.length; i++) keep[i] = make.get();
        return Math.round((Bench.allocatedBytes() - b0) / (double) keep.length);
    }

    public static void main(String[] args) {
        System.out.println(Bench.jvm());
        System.out.printf("bytes an object: AtomicLong %d, padded by hand %d, @Contended %d%n",
                bytesEach(AtomicLong::new), bytesEach(Hand::new), bytesEach(Marked::new));
        System.out.println(Bench.run("plain long fields, side by side", N, () -> {
            Plain p = new Plain();
            both(() -> { for (long k = 0; k < N; k++) p.a++; },
                 () -> { for (long k = 0; k < N; k++) p.b++; });
            check(p.a + p.b);
            return p.a + p.b;
        }));
        System.out.println(slots(8));
        System.out.println(slots(128));
        System.out.println(atomics("AtomicLong, made one after the other", AtomicLong::new));
        System.out.println(atomics("AtomicLong, padded by hand", Hand::new));
        System.out.println(atomics("AtomicLong, @Contended", Marked::new));
        System.out.printf("each thread added %,d times; no add was lost%n", N);
    }
}
