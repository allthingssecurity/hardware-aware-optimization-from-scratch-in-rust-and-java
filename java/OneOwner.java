// run: java java/OneOwner.java code/day.txt
import java.lang.management.ManagementFactory;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.concurrent.atomic.AtomicLong;
import java.util.concurrent.atomic.AtomicLongArray;
import java.util.concurrent.locks.ReentrantLock;

/**
 * Chapter 8: the pass over the day's ticks (the book and the statistics), done by one thread,
 * the single writer, and by four threads that share one ledger: under synchronized, under a
 * ReentrantLock, or with atomics and compareAndSet. The ticks are parsed into a store first
 * (FlatReplay.loadStore, outside the timer) and dealt to the threads in chunks of 1,024. "In
 * turn": each thread waits until every earlier chunk has been applied, so the book sees the
 * day's order. "Free": the threads apply whenever they get there. Each line gives the
 * digest, the time a tick, and the cores busy over 200 ms more of the same work.
 *
 *   java java/OneOwner.java code/day.txt
 *
 * (from the book's folder).
 */
public class OneOwner {
    static final int THREADS = 4, CHUNK = 1024;

    /** The shared ledger behind one lock or another. */
    interface Apply {
        void apply(int sym, byte side, int price, int qty);
    }

    /** Every field an atomic; a book's bid and ask packed in one long, changed by CAS. */
    static final class AtomicLedger {
        final AtomicLong ticks = new AtomicLong(), quotes = new AtomicLong(),
                crossed = new AtomicLong(), retries = new AtomicLong();
        final AtomicLongArray book = new AtomicLongArray(8), trades = new AtomicLongArray(8),
                volume = new AtomicLongArray(8), notional = new AtomicLongArray(8),
                low = new AtomicLongArray(8), high = new AtomicLongArray(8);

        AtomicLedger() {
            for (int k = 0; k < 8; k++) low.set(k, Long.MAX_VALUE);
        }

        void apply(int sym, byte side, int price, int qty) {
            ticks.getAndIncrement();
            if (side == 'T') {
                trades.getAndIncrement(sym);
                volume.getAndAdd(sym, qty);
                notional.getAndAdd(sym, (long) price * qty);
                low.accumulateAndGet(sym, price, Math::min);
                high.accumulateAndGet(sym, price, Math::max);
                return;
            }
            quotes.getAndIncrement();
            long old = book.get(sym), now;
            while (true) {
                now = side == 'B' ? (long) price << 32 | (old & 0xffff_ffffL)
                        : (old & ~0xffff_ffffL) | price;
                if (book.compareAndSet(sym, old, now)) break;
                old = book.get(sym);
                retries.getAndIncrement();
            }
            long bid = now >>> 32, ask = now & 0xffff_ffffL;
            if (bid > 0 && ask > 0 && bid >= ask) crossed.getAndIncrement();
        }

        LookupReplay.Ledger ledger() {
            LookupReplay.Ledger l = new LookupReplay.Ledger();
            l.ticks = ticks.get();
            l.quotes = quotes.get();
            l.crossed = crossed.get();
            for (int k = 0; k < 8; k++) {
                l.book[0][k] = book.get(k) >>> 32;
                l.book[1][k] = book.get(k) & 0xffff_ffffL;
                l.trades[k] = trades.get(k);
                l.volume[k] = volume.get(k);
                l.notional[k] = notional.get(k);
                l.low[k] = l.trades[k] > 0 ? low.get(k) : 0;
                l.high[k] = high.get(k);
            }
            return l;
        }
    }

    /** The pass by one thread: the single writer. */
    static LookupReplay.Ledger oneWriter(FlatReplay.Store s) {
        LookupReplay.Ledger l = new LookupReplay.Ledger();
        for (int i = 0; i < s.n; i++) l.apply(s.sym[i], s.side[i], s.price[i], s.qty[i]);
        return l;
    }

    /** The turn: chunks applied so far, 128 bytes from anything else. */
    static final class Turn {
        long p0, p1, p2, p3, p4, p5, p6, p7, p8, p9, p10, p11, p12, p13, p14, p15;
        final AtomicLong done = new AtomicLong();
    }

    /** The pass by THREADS threads, each applying its chunks through `a`. */
    static void shared(FlatReplay.Store s, Apply a, boolean inTurn) throws InterruptedException {
        int chunks = (s.n + CHUNK - 1) / CHUNK;
        Turn turn = new Turn();
        Thread[] ts = new Thread[THREADS];
        for (int t = 0; t < THREADS; t++) {
            int first = t;
            ts[t] = new Thread(() -> {
                for (int j = first; j < chunks; j += THREADS) {
                    if (inTurn) {
                        while (turn.done.get() != j) Thread.onSpinWait();
                    }
                    for (int i = j * CHUNK, end = Math.min(s.n, i + CHUNK); i < end; i++) {
                        a.apply(s.sym[i], s.side[i], s.price[i], s.qty[i]);
                    }
                    if (inTurn) turn.done.set(j + 1);
                }
            });
            ts[t].start();
        }
        for (Thread t : ts) t.join();
    }

    static final com.sun.management.OperatingSystemMXBean OS =
            (com.sun.management.OperatingSystemMXBean) ManagementFactory.getOperatingSystemMXBean();

    /** Bench.run, then the cores busy over 200 ms more of the same work (OwnerReplay.busy). */
    static void time(String name, long n, java.util.function.LongSupplier work) {
        Bench.Report r = Bench.run(name, n, work);
        long c0 = OS.getProcessCpuTime(), t0 = System.nanoTime(), t;
        do {
            Bench.consume(work.getAsLong());
        } while ((t = System.nanoTime()) - t0 < 200_000_000L);
        double cores = (OS.getProcessCpuTime() - c0) / (double) (t - t0);
        System.out.printf("%s%n  %.2f cores busy%n", r, cores);
    }

    static String digest(NaiveReplay.Summary s) {
        return FlatReplay.hex(NaiveReplay.digest(s));
    }

    interface Run {
        LookupReplay.Ledger run() throws InterruptedException;
    }

    static long ticks(Run r) {
        try {
            return r.run().ticks;
        } catch (InterruptedException e) {
            throw new IllegalStateException(e);
        }
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            System.err.println("usage: java java/OneOwner.java FILE (a text file from brisk gen --text)");
            System.exit(1);
        }
        if (System.getProperty("brisk.warmup") == null && System.getenv("BRISK_WARMUP") == null) {
            System.setProperty("brisk.warmup", "20");
        }
        byte[] day = Files.readAllBytes(Path.of(args[0]));
        int n = (int) NaiveReplay.countTicks(day);
        FlatReplay.Store store = FlatReplay.loadStore(day, n);
        System.out.println(Bench.jvm());
        String want = digest(NaiveReplay.replay(day));
        for (boolean inTurn : new boolean[] {true, false}) {
            String how = inTurn ? "in turn" : "free";
            Run sync = () -> {
                LookupReplay.Ledger l = new LookupReplay.Ledger();
                shared(store, (y, d, p, q) -> {
                    synchronized (l) {
                        l.apply(y, d, p, q);
                    }
                }, inTurn);
                return l;
            };
            Run lock = () -> {
                LookupReplay.Ledger l = new LookupReplay.Ledger();
                ReentrantLock k = new ReentrantLock();
                shared(store, (y, d, p, q) -> {
                    k.lock();
                    try {
                        l.apply(y, d, p, q);
                    } finally {
                        k.unlock();
                    }
                }, inTurn);
                return l;
            };
            Run cas = () -> {
                AtomicLedger l = new AtomicLedger();
                shared(store, l::apply, inTurn);
                return l.ledger();
            };
            if (inTurn) {
                System.out.println("digest " + digest(oneWriter(store).summary())
                        + " (one writer; naive " + want + ")");
                time("one writer", n, () -> oneWriter(store).ticks);
            }
            for (Object[] c : new Object[][] {{"synchronized", sync}, {"ReentrantLock", lock},
                    {"compareAndSet", cas}}) {
                Run r = (Run) c[1];
                String name = THREADS + " threads, " + c[0] + ", " + how;
                LookupReplay.Ledger l = r.run();
                String d = digest(l.summary());
                System.out.println("digest " + d + " (" + name + "): "
                        + (d.equals(want) ? "the same" : "DIFFERENT") + " answer; "
                        + l.crossed + " crossed");
                time(name, n, () -> ticks(r));
            }
        }
    }
}
