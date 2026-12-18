// run: java java/RingQueue.java
import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.util.concurrent.ArrayBlockingQueue;

/**
 * Chapter 7: Tom's ring, brisk's ring.rs in Java, against the JDK's ArrayBlockingQueue. Ten
 * million longs go from one thread to another; every run checks their sum. The ring is a long[]
 * of 1024 slots and a long[] holding the two counters 128 bytes apart (head at element 16, tail
 * at element 32), reached through a VarHandle: setRelease to publish, getAcquire to read the
 * other side's counter, as in Rust. Three steps, as in the chapter (naive, cached, batch 64),
 * then the batched ring with volatile accesses instead (setVolatile, getVolatile), then
 * ArrayBlockingQueue(1024), whose put and take each take its lock.
 *
 *   java java/RingQueue.java          (from the book's folder)
 *
 * One operation is one message, sent and received.
 */
public class RingQueue {
    static final VarHandle LONGS = MethodHandles.arrayElementVarHandle(long[].class);
    static final int SLOTS = 1024, MASK = SLOTS - 1, HEAD = 16, TAIL = 32;
    static final long N = 10_000_000L;

    /** The ring's slots and counters; one producer thread and one consumer thread. */
    static final class Ring {
        final long[] slots = new long[SLOTS];
        final long[] counters = new long[48];
        final boolean volatileAccess;

        Ring(boolean volatileAccess) {
            this.volatileAccess = volatileAccess;
        }

        void publish(int at, long v) {
            if (volatileAccess) LONGS.setVolatile(counters, at, v);
            else LONGS.setRelease(counters, at, v);
        }

        long read(int at) {
            return volatileAccess ? (long) LONGS.getVolatile(counters, at)
                    : (long) LONGS.getAcquire(counters, at);
        }
    }

    /** Step 1: read the other counter and publish for every message. */
    static void sendNaive(Ring r, long n) {
        for (long tail = 0; tail < n; tail++) {
            while (tail - r.read(HEAD) == SLOTS) { }
            r.slots[(int) tail & MASK] = tail;
            r.publish(TAIL, tail + 1);
        }
    }

    static long receiveNaive(Ring r, long n) {
        long sum = 0;
        for (long head = 0; head < n; head++) {
            while (r.read(TAIL) == head) { }
            sum += r.slots[(int) head & MASK];
            r.publish(HEAD, head + 1);
        }
        return sum;
    }

    /** Steps 2 and 3: a copy of the other counter, read only when full; publish every batch. */
    static void send(Ring r, long n, int batch) {
        long head = 0, published = 0;
        for (long tail = 0; tail < n; ) {
            if (tail - head == SLOTS) {
                r.publish(TAIL, tail);
                published = tail;
                while (tail - (head = r.read(HEAD)) == SLOTS) { }
            }
            r.slots[(int) tail & MASK] = tail;
            tail++;
            if (tail - published >= batch) {
                r.publish(TAIL, tail);
                published = tail;
            }
        }
        r.publish(TAIL, n);
    }

    static long receive(Ring r, long n, int batch) {
        long sum = 0, tail = 0, published = 0;
        for (long head = 0; head < n; ) {
            if (head == tail) {
                r.publish(HEAD, head);
                published = head;
                while ((tail = r.read(TAIL)) == head) { }
            }
            sum += r.slots[(int) head & MASK];
            head++;
            if (head - published >= batch) {
                r.publish(HEAD, head);
                published = head;
            }
        }
        return sum;
    }

    /** One run: a producer thread and this thread as the consumer; returns the sum. */
    static long throughRing(int batch, boolean volatileAccess) throws InterruptedException {
        Ring r = new Ring(volatileAccess);
        Thread p = new Thread(() -> {
            if (batch == 0) sendNaive(r, N);
            else send(r, N, batch);
        });
        p.start();
        long sum = batch == 0 ? receiveNaive(r, N) : receive(r, N, batch);
        p.join();
        return sum;
    }

    static long throughQueue() throws InterruptedException {
        ArrayBlockingQueue<Long> q = new ArrayBlockingQueue<>(SLOTS);
        Thread p = new Thread(() -> {
            try {
                for (long i = 0; i < N; i++) q.put(i);
            } catch (InterruptedException e) {
                throw new RuntimeException(e);
            }
        });
        p.start();
        long sum = 0;
        for (long i = 0; i < N; i++) sum += q.take();
        p.join();
        return sum;
    }

    interface Work {
        long run() throws InterruptedException;
    }

    static void bench(String name, Work w) {
        long want = N * (N - 1) / 2;
        Bench.Report r = Bench.run(name, N, () -> {
            try {
                long s = w.run();
                if (s != want) throw new IllegalStateException(name + ": a message was lost");
                return s;
            } catch (InterruptedException e) {
                throw new RuntimeException(e);
            }
        });
        System.out.println(r);
    }

    public static void main(String[] args) {
        System.out.println(Bench.jvm());
        bench("naive", () -> throughRing(0, false));
        bench("cached", () -> throughRing(1, false));
        bench("batch 64", () -> throughRing(64, false));
        bench("batch 64, volatile", () -> throughRing(64, true));
        bench("ArrayBlockingQueue", RingQueue::throughQueue);
        System.out.printf("%,d messages a run, %d slots; every run's sum %,d: none lost%n", N,
                SLOTS, N * (N - 1) / 2);
    }
}
