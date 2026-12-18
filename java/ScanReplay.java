// run: java --add-modules jdk.incubator.vector java/ScanReplay.java code/day.txt
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import jdk.incubator.vector.ByteVector;
import jdk.incubator.vector.VectorMask;
import jdk.incubator.vector.VectorSpecies;

/**
 * Chapter 5: Tom's replay with the day's commas and line ends found first, as brisk's
 * `--scan` does: one byte at a time, or sixteen at a time with the Vector API. Then each
 * line's fields are cut at its five commas and parsed as LookupReplay (chapter 4) parses
 * them. The same digest as every replay. NaiveReplay, FlatReplay and LookupReplay (beside
 * this file) are the controls, timed in the same run.
 *
 * The Vector API is still incubating in JDK 25, so its module is named on the command line:
 *
 *   java --add-modules jdk.incubator.vector java/ScanReplay.java code/day.txt
 *
 * (from the book's folder).
 */
public class ScanReplay {
    /**
     * 16 lanes of one byte: one NEON register. Chapter 10: with -Dbrisk.scan=widest, the widest
     * register this JVM offers on this machine (FullReplay --wide sets it).
     */
    static final VectorSpecies<Byte> B = "widest".equals(System.getProperty("brisk.scan"))
            ? ByteVector.SPECIES_PREFERRED : ByteVector.SPECIES_128;

    /** Where every comma and line end is, one byte at a time. Returns how many. */
    static int sepsBytes(byte[] d, int[] out) {
        int k = 0;
        for (int i = 0; i < d.length; i++) {
            if (d[i] == ',' || d[i] == '\n') out[k++] = i;
        }
        return k;
    }

    /** The same, sixteen bytes at a time. */
    static int sepsVector(byte[] d, int[] out) {
        int k = 0, i = 0;
        for (; i < B.loopBound(d.length); i += B.length()) {
            ByteVector v = ByteVector.fromArray(B, d, i);
            VectorMask<Byte> hit = v.eq((byte) ',').or(v.eq((byte) '\n'));
            for (long m = hit.toLong(); m != 0; m &= m - 1) {
                out[k++] = i + Long.numberOfTrailingZeros(m);
            }
        }
        for (; i < d.length; i++) {
            if (d[i] == ',' || d[i] == '\n') out[k++] = i;
        }
        return k;
    }

    interface Scan {
        int find(byte[] d, int[] out);
    }

    /** Six positions a tick, and room for the comment line's. */
    static int[] positions(int ticks) {
        return new int[6 * ticks + 64];
    }

    /** Cut each line at its five commas and parse its six fields into the store. */
    static FlatReplay.Store load(byte[] d, int n, Scan scan) {
        int[] seps = positions(n);
        int count = scan.find(d, seps);
        String s = new String(d, StandardCharsets.ISO_8859_1);
        FlatReplay.Store store = new FlatReplay.Store(n);
        int k = 0, i = 0;
        while (i < d.length) {
            if (d[i] == '#' || d[i] == '\n') {
                while (k < count && d[seps[k]] != '\n') k++;
                i = k < count ? seps[k++] + 1 : d.length;
                continue;
            }
            if (k + 4 >= count) throw new IllegalArgumentException("bad line at byte " + i);
            int c1 = seps[k], c2 = seps[k + 1], c3 = seps[k + 2], c4 = seps[k + 3];
            int c5 = seps[k + 4];
            int end = k + 5 < count ? seps[k + 5] : d.length;
            int dot = c5 - 2;
            if (d[c1] != ',' || d[c2] != ',' || d[c3] != ',' || d[c4] != ',' || d[c5] != ','
                    || (end < d.length && d[end] != '\n') || d[dot] != '.' || c4 != c3 + 2) {
                throw new IllegalArgumentException("bad line: " + s.substring(i, end));
            }
            int t = c1 + 1;
            long secs = (Long.parseLong(s, t, t + 2, 10) * 60
                    + Long.parseLong(s, t + 3, t + 5, 10)) * 60
                    + Long.parseLong(s, t + 6, t + 8, 10);
            int price = Integer.parseInt(s, c4 + 1, dot, 10) * 10
                    + Integer.parseInt(s, dot + 1, c5, 10);
            store.add(Integer.parseInt(s, i, c1, 10),
                    secs * 1_000_000_000L + Long.parseLong(s, t + 9, c2, 10),
                    LookupReplay.symbol(s, c2 + 1, c3), d[c3 + 1], price,
                    Integer.parseInt(s, c5 + 1, end, 10));
            k += 6;
            i = end + 1;
        }
        return store;
    }

    /** The store, then chapter 4's pass over it. */
    static LookupReplay.Ledger replay(byte[] day, int n, Scan scan) {
        FlatReplay.Store store = load(day, n, scan);
        LookupReplay.Ledger l = new LookupReplay.Ledger();
        for (int i = 0; i < store.n; i++) {
            l.apply(store.sym[i], store.side[i], store.price[i], store.qty[i]);
        }
        return l;
    }

    static String digest(NaiveReplay.Summary s) {
        return FlatReplay.hex(NaiveReplay.digest(s));
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            System.err.println("usage: java --add-modules jdk.incubator.vector"
                    + " java/ScanReplay.java FILE (a text file from brisk gen --text)");
            System.exit(1);
        }
        if (System.getProperty("brisk.warmup") == null && System.getenv("BRISK_WARMUP") == null) {
            System.setProperty("brisk.warmup", "20");
        }
        byte[] day = Files.readAllBytes(Path.of(args[0]));
        int n = (int) NaiveReplay.countTicks(day);
        System.out.println(Bench.jvm());
        // The naive replay is timed first, in a JVM that has run nothing else: timed after
        // the scan code had run, it took 1.8 times as long and allocated 1,193 bytes a tick
        // instead of 1,081 (results/raw/warstories-ch05.md).
        System.out.println(Bench.run("naive replay", n, () -> NaiveReplay.replay(day).ticks));
        int[] a = positions(n), b = positions(n);
        int ka = sepsBytes(day, a), kb = sepsVector(day, b);
        System.out.printf("%,d commas and line ends, the same from both scans: %s%n", ka,
                java.util.Arrays.equals(a, 0, ka, b, 0, kb) ? "yes" : "NO");
        System.out.println("digest " + digest(NaiveReplay.replay(day)) + " (naive)");
        System.out.println("digest " + digest(LookupReplay.replay(day, n).summary()) + " (lookup)");
        System.out.println("digest " + digest(replay(day, n, ScanReplay::sepsVector).summary())
                + " (scan)");
        System.out.println(Bench.run("lookup replay", n, () -> LookupReplay.replay(day, n).ticks));
        System.out.println(Bench.run("scan replay", n,
                () -> replay(day, n, ScanReplay::sepsVector).ticks));
        System.out.println(Bench.run("scan, one byte at a time", n, () -> sepsBytes(day, a)));
        // "16 bytes" on every machine unless -Dbrisk.scan=widest (chapter 10)
        System.out.println(Bench.run("scan, " + B.vectorByteSize() + " bytes, Vector API", n,
                () -> sepsVector(day, b)));
    }
}
