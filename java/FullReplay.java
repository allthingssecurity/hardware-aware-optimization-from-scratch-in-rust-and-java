// run: java --add-modules jdk.incubator.vector java/FullReplay.java code/day.txt
// and: java --add-modules jdk.incubator.vector java/FullReplay.java --wide code/day.txt
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.function.LongSupplier;

/**
 * Chapter 10: Tom's column of the running table, every row in one JVM, as brisk's `replay
 * --bench --all` does for Rust. Each row's replay is the one its chapter timed (row 9 times each
 * tick's wait, not the replay: LiveReplay). Every row is checked against the naive replay's
 * digest first, then timed, the naive replay first in a JVM that has run nothing else
 * (warstories-ch05.md), each with the cores it kept busy.
 *
 * With --wide, row 10: row 8's replay with the day's commas and line ends found in the widest
 * register the Vector API offers on this machine (ScanReplay, -Dbrisk.scan=widest), timed after
 * the naive replay in a JVM of its own, since the width is fixed when the JVM first loads
 * ScanReplay.
 *
 *   java --add-modules jdk.incubator.vector java/FullReplay.java code/day.txt
 *   java --add-modules jdk.incubator.vector java/FullReplay.java --wide code/day.txt
 *
 * (from the book's folder).
 */
public class FullReplay {
    record Row(int row, String name, LongSupplier work) {}

    public static void main(String[] args) throws Exception {
        boolean wide = args.length == 2 && args[0].equals("--wide");
        if (args.length != 1 && !wide) {
            System.err.println("usage: java --add-modules jdk.incubator.vector"
                    + " java/FullReplay.java [--wide] FILE (a text file from brisk gen --text)");
            System.exit(1);
        }
        if (wide) System.setProperty("brisk.scan", "widest");
        if (System.getProperty("brisk.warmup") == null && System.getenv("BRISK_WARMUP") == null) {
            System.setProperty("brisk.warmup", "20");
        }
        byte[] day = Files.readAllBytes(Path.of(args[args.length - 1]));
        int n = (int) NaiveReplay.countTicks(day);
        double mine = OwnerReplay.MINE;
        Row[] rows = {
            new Row(1, "naive replay", () -> NaiveReplay.replay(day).ticks),
            new Row(2, "in-place replay", () -> NaiveReplay.replayInPlace(day).ticks),
            new Row(3, "store replay",
                    () -> FlatReplay.replay(FlatReplay.loadStore(day, n)).ticks),
            new Row(4, "lookup replay", () -> LookupReplay.replay(day, n).ticks),
            new Row(5, "scan replay", () -> ScanReplay.replay(day, n, ScanReplay::sepsVector).ticks),
            new Row(6, "4 threads, counters padded", () -> SplitReplay.replay(day, 4,
                    SplitReplay.Layout.PADDED, SplitReplay.counts(4)).ticks),
            new Row(7, "rings, mine " + mine, () -> RingReplay.replay(day, mine).ticks),
            new Row(8, "one owner, yield",
                    () -> OwnerReplay.replay(day, mine, OwnerReplay.Wait.YIELD).ticks),
        };
        if (wide) {
            rows = new Row[] {rows[0], new Row(10, "one owner, yield, widest scan", rows[7].work())};
        }
        System.out.println(Bench.jvm());
        Row naive = rows[0];
        System.out.println(OwnerReplay.busy("row 1, " + naive.name(), n, naive.work()));
        String want = ScanReplay.digest(NaiveReplay.replay(day));
        if (wide) System.out.println("scan register: " + ScanReplay.B);
        for (Row r : rows) {
            String d = r.row() == 1 ? want : digestOf(r.row(), day, n, mine);
            System.out.println("digest row " + r.row() + " " + d);
            if (!d.equals(want)) throw new IllegalStateException("row " + r.row() + " differs");
        }
        for (int i = 1; i < rows.length; i++) {
            Row r = rows[i];
            System.out.println(OwnerReplay.busy("row " + r.row() + ", " + r.name(), n, r.work()));
        }
    }

    /** The digest of row `row`'s replay of the day. */
    static String digestOf(int row, byte[] day, int n, double mine) {
        NaiveReplay.Summary s = switch (row) {
            case 2 -> NaiveReplay.replayInPlace(day);
            case 3 -> FlatReplay.replay(FlatReplay.loadStore(day, n)).summary();
            case 4 -> LookupReplay.replay(day, n).summary();
            case 5 -> ScanReplay.replay(day, n, ScanReplay::sepsVector).summary();
            case 6 -> SplitReplay.replay(day, 4, SplitReplay.Layout.PADDED,
                    SplitReplay.counts(4)).summary();
            case 7 -> RingReplay.replay(day, mine).summary();
            default -> OwnerReplay.replay(day, mine, OwnerReplay.Wait.YIELD).summary();
        };
        return ScanReplay.digest(s);
    }
}
