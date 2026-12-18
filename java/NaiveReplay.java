import java.io.BufferedReader;
import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashMap;
import java.util.Locale;

/**
 * Chapter 1: the naive replay in Java, line for line the same work as
 * brisk's (code/brisk/src/replay.rs): read each line as a new String,
 * split it at its commas, keep each instrument's book and statistics in a
 * HashMap keyed by its name. It prints the same digest as brisk.
 *
 *   java java/NaiveReplay.java code/day.txt       (from the book's folder)
 *   java java/NaiveReplay.java --in-place code/day.txt
 *
 * --in-place (chapter 2) also times replayInPlace, which decodes the day
 * once into one String and cuts each line out of it, instead of reading
 * the lines through a BufferedReader.
 *
 * The file is read into memory once, before the clock starts; Bench (beside
 * this file) warms up (20 replays here) and times 7 runs, one tick being
 * one operation.
 */
public class NaiveReplay {
    static final String[] SYMBOLS = {"ALDR", "BRKH", "CAVN", "DUNM", "ELMS", "FROW", "GLEN", "HTHR"};

    /** The best prices of one instrument, in tenths of a penny (0: none yet). */
    static final class Book {
        long bid, ask;
    }

    /** One instrument's trades, volume, sum of price × quantity, low, high. */
    static final class Stats {
        long trades, volume, notional, low, high;

        long vwap() { return volume == 0 ? 0 : notional / volume; }
    }

    /** What a replay computed. */
    static final class Summary {
        long ticks, quotes, crossed;
        final HashMap<String, Book> books = new HashMap<>();
        final HashMap<String, Stats> stats = new HashMap<>();
    }

    /** One parsed line, as the naive parser makes it. */
    record Tick(long seq, long tsNs, String symbol, char side, long price, long qty) {}

    /** Parse "17,08:00:01.234567890,ALDR,T,1234.5,300". */
    static Tick parse(String line) {
        String[] f = line.split(",");
        if (f.length != 6) throw new IllegalArgumentException(f.length + " fields, want 6: " + line);
        String[] p = f[4].split("\\.");
        if (p.length != 2 || f[3].length() != 1) throw new IllegalArgumentException("bad line: " + line);
        long price = Long.parseLong(p[0]) * 10 + Long.parseLong(p[1]);
        return new Tick(Long.parseLong(f[0]), parseTime(f[1]), f[2], f[3].charAt(0), price,
                Long.parseLong(f[5]));
    }

    /** Apply one tick: the book stage, then the stats stage. */
    static void apply(Summary s, Tick t) {
        s.ticks++;
        switch (t.side()) {
            case 'B', 'A' -> {
                s.quotes++;
                Book b = s.books.computeIfAbsent(t.symbol(), k -> new Book());
                if (t.side() == 'B') b.bid = t.price();
                else b.ask = t.price();
                if (b.bid > 0 && b.ask > 0 && b.bid >= b.ask) s.crossed++;
            }
            case 'T' -> {
                Stats st = s.stats.computeIfAbsent(t.symbol(), k -> new Stats());
                if (st.trades == 0 || t.price() < st.low) st.low = t.price();
                st.high = Math.max(st.high, t.price());
                st.trades++;
                st.volume += t.qty();
                st.notional += t.price() * t.qty();
            }
            default -> throw new IllegalArgumentException("side " + t.side() + " is not B, A or T");
        }
    }

    /** "08:00:01.234567890" as nanoseconds since midnight. */
    static long parseTime(String t) {
        String[] hmsFrac = t.split("\\.");
        String[] hms = hmsFrac[0].split(":");
        if (hms.length != 3 || hmsFrac[1].length() != 9) throw new IllegalArgumentException("time " + t);
        long secs = (Long.parseLong(hms[0]) * 60 + Long.parseLong(hms[1])) * 60 + Long.parseLong(hms[2]);
        return secs * 1_000_000_000L + Long.parseLong(hmsFrac[1]);
    }

    /** The naive replay: reader, parser, book, stats. */
    static Summary replay(byte[] data) {
        Summary s = new Summary();
        try (BufferedReader r = new BufferedReader(
                new InputStreamReader(new ByteArrayInputStream(data), StandardCharsets.UTF_8))) {
            String line;
            while ((line = r.readLine()) != null) {
                if (line.isEmpty() || line.startsWith("#")) continue;
                apply(s, parse(line));
            }
        } catch (IOException e) {
            throw new RuntimeException(e);
        }
        return s;
    }

    /**
     * Chapter 2: the day decoded once, each line cut out of it. The parser
     * still needs each line as a String of its own (split works on one), so
     * substring makes one, as readLine did.
     */
    static Summary replayInPlace(byte[] data) {
        String day = new String(data, StandardCharsets.UTF_8);
        Summary s = new Summary();
        for (int from = 0; from < day.length(); ) {
            int end = day.indexOf('\n', from);
            if (end < 0) end = day.length();
            if (end > from && day.charAt(from) != '#') {
                apply(s, parse(day.substring(from, end)));
            }
            from = end + 1;
        }
        return s;
    }

    /** The ticks in the file (lines that are not empty and not # comments), for "per tick". */
    static long countTicks(byte[] data) {
        long n = 0;
        boolean start = true, tick = false;
        for (byte x : data) {
            if (start) tick = x != '#' && x != '\n';
            start = x == '\n';
            if (start && tick) n++;
        }
        return n;
    }

    static String pence(long tenths) { return tenths / 10 + "." + tenths % 10; }

    /** The table brisk replay prints, one instrument a line. */
    static String table(Summary s) {
        StringBuilder b = new StringBuilder(
                "symbol   trades     volume      vwap       low      high       bid       ask\n");
        for (String sym : SYMBOLS) {
            Stats t = s.stats.getOrDefault(sym, new Stats());
            Book k = s.books.getOrDefault(sym, new Book());
            b.append(String.format(Locale.ROOT, "%-6s %8d %10d %9s %9s %9s %9s %9s\n", sym, t.trades, t.volume,
                    pence(t.vwap()), pence(t.low), pence(t.high), pence(k.bid), pence(k.ask)));
        }
        return b.toString();
    }

    /** brisk's digest: FNV-1a (64 bits) of the counts and the table. */
    static long digest(Summary s) {
        String text = s.ticks + " " + s.quotes + " " + s.crossed + "\n" + table(s);
        long h = 0xcbf29ce484222325L;
        for (byte x : text.getBytes(StandardCharsets.UTF_8)) {
            h ^= (x & 0xff);
            h *= 0x100000001b3L;
        }
        return h;
    }

    public static void main(String[] args) throws IOException {
        boolean inPlace = args.length == 2 && args[0].equals("--in-place");
        if (args.length != 1 && !inPlace) {
            System.err.println("usage: java java/NaiveReplay.java [--in-place] FILE"
                    + " (a text file from brisk gen --text)");
            System.exit(1);
        }
        // The JIT needs about a dozen replays to finish compiling this one
        // (runs in order with -Dbrisk.warmup=0 show it), so this program
        // warms up for 20 unless told otherwise.
        if (System.getProperty("brisk.warmup") == null && System.getenv("BRISK_WARMUP") == null) {
            System.setProperty("brisk.warmup", "20");
        }
        byte[] data = Files.readAllBytes(Path.of(args[args.length - 1]));
        System.out.println(Bench.jvm());
        System.out.println("warm-up: " + Bench.WARMUP + " replays, then " + Bench.RUNS + " timed");
        long ticks = countTicks(data);
        Bench.Report r = Bench.run("naive replay", ticks, () -> replay(data).ticks);
        Summary s = replay(data);
        System.out.println(String.format(Locale.ROOT, "%,d ticks: %,d quotes, %,d trades, %,d crossed",
                s.ticks, s.quotes, s.ticks - s.quotes, s.crossed));
        System.out.println(String.format("digest %016x", digest(s)));
        printReport(r);
        if (inPlace) {
            long d = digest(replayInPlace(data));
            System.out.println(String.format("digest in place %016x", d));
            printReport(Bench.run("in-place replay", ticks, () -> replayInPlace(data).ticks));
        }
    }

    static void printReport(Bench.Report r) {
        System.out.println(r);
        StringBuilder b = new StringBuilder("runs in order, ns per tick:");
        for (double ns : r.nsPerOp()) b.append(' ').append(Bench.fmt(ns));
        System.out.println(b);
    }
}
