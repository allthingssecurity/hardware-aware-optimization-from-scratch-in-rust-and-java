import java.nio.file.Files;
import java.nio.file.Path;

/**
 * Chapter 4: Tom's store replay (FlatReplay, chapter 3) with its two
 * searches replaced by lookups, as brisk's `--lookup` does: the instrument
 * from its first letter (the eight names start with A to H), the kind of
 * tick from a table of 256 entries, and the book's bid or ask chosen by
 * the kind's number instead of an if. The same digest as every replay.
 * NaiveReplay and FlatReplay (beside this file) are the controls, timed in
 * the same run.
 *
 *   java java/LookupReplay.java code/day.txt          (from the book's folder)
 */
public class LookupReplay {
    static final String[] SYMBOLS = NaiveReplay.SYMBOLS;

    /** The kind of tick for each byte: 0 bid, 1 ask, 2 trade, 3 not a kind. */
    static final byte[] KIND = new byte[256];

    static {
        java.util.Arrays.fill(KIND, (byte) 3);
        KIND['B'] = 0;
        KIND['A'] = 1;
        KIND['T'] = 2;
    }

    /** The instrument's number from its first letter, checked against its name. */
    static int symbol(String s, int from, int to) {
        int k = s.charAt(from) - 'A';
        if (k >= 0 && k < SYMBOLS.length && to - from == SYMBOLS[k].length() && s.startsWith(SYMBOLS[k], from)) {
            return k;
        }
        throw new IllegalArgumentException("unknown symbol " + s.substring(from, to));
    }

    /** FlatReplay.parse, with the lookup for the instrument. */
    static void parse(String s, FlatReplay.Sink out) {
        for (int i = 0, end; i < s.length(); i = end + 1) {
            end = s.indexOf('\n', i);
            if (end < 0) end = s.length();
            if (end == i || s.charAt(i) == '#') continue;
            int c1 = s.indexOf(',', i), c2 = s.indexOf(',', c1 + 1), c3 = s.indexOf(',', c2 + 1);
            int c4 = s.indexOf(',', c3 + 1), c5 = s.indexOf(',', c4 + 1), dot = s.indexOf('.', c4 + 1);
            if (c5 < 0 || c5 > end || dot < 0 || dot > c5 || c4 != c3 + 2) {
                throw new IllegalArgumentException("bad line: " + s.substring(i, end));
            }
            int t = c1 + 1;
            long secs = (Long.parseLong(s, t, t + 2, 10) * 60 + Long.parseLong(s, t + 3, t + 5, 10)) * 60
                    + Long.parseLong(s, t + 6, t + 8, 10);
            int sym = symbol(s, c2 + 1, c3);
            int price = Integer.parseInt(s, c4 + 1, dot, 10) * 10 + Integer.parseInt(s, dot + 1, c5, 10);
            out.add(Integer.parseInt(s, i, c1, 10), secs * 1_000_000_000L + Long.parseLong(s, t + 9, c2, 10),
                    sym, (byte) s.charAt(c3 + 1), price, Integer.parseInt(s, c5 + 1, end, 10));
        }
    }

    /** The eight books and statistics; the book is two rows, bid and ask, picked by the kind. */
    static final class Ledger {
        long ticks, quotes, crossed;
        final long[][] book = new long[2][8];
        final long[] trades = new long[8], volume = new long[8], notional = new long[8];
        final long[] low = new long[8], high = new long[8];

        void apply(int sym, byte side, int price, int qty) {
            ticks++;
            int k = KIND[side & 0xff];
            if (k < 2) {
                quotes++;
                book[k][sym] = price;
                long bid = book[0][sym], ask = book[1][sym];
                if (bid > 0 && ask > 0 && bid >= ask) crossed++;
            } else if (k == 2) {
                if (trades[sym] == 0 || price < low[sym]) low[sym] = price;
                high[sym] = Math.max(high[sym], price);
                trades[sym]++;
                volume[sym] += qty;
                notional[sym] += (long) price * qty;
            } else {
                throw new IllegalArgumentException("side " + (char) side + " is not B, A or T");
            }
        }

        /** The same answer in NaiveReplay's form, for its digest. */
        NaiveReplay.Summary summary() {
            NaiveReplay.Summary s = new NaiveReplay.Summary();
            s.ticks = ticks;
            s.quotes = quotes;
            s.crossed = crossed;
            for (int k = 0; k < 8; k++) {
                NaiveReplay.Book b = s.books.computeIfAbsent(SYMBOLS[k], x -> new NaiveReplay.Book());
                b.bid = book[0][k];
                b.ask = book[1][k];
                NaiveReplay.Stats t = s.stats.computeIfAbsent(SYMBOLS[k], x -> new NaiveReplay.Stats());
                t.trades = trades[k];
                t.volume = volume[k];
                t.notional = notional[k];
                t.low = low[k];
                t.high = high[k];
            }
            return s;
        }
    }

    static Ledger replay(byte[] day, int n) {
        FlatReplay.Store store = new FlatReplay.Store(n);
        parse(FlatReplay.text(day), store::add);
        Ledger l = new Ledger();
        for (int i = 0; i < store.n; i++) l.apply(store.sym[i], store.side[i], store.price[i], store.qty[i]);
        return l;
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            System.err.println("usage: java java/LookupReplay.java FILE (a text file from brisk gen --text)");
            System.exit(1);
        }
        if (System.getProperty("brisk.warmup") == null && System.getenv("BRISK_WARMUP") == null) {
            System.setProperty("brisk.warmup", "20");
        }
        byte[] day = Files.readAllBytes(Path.of(args[0]));
        int n = (int) NaiveReplay.countTicks(day);
        System.out.println(Bench.jvm());
        System.out.println("digest " + FlatReplay.hex(NaiveReplay.digest(NaiveReplay.replay(day))) + " (naive)");
        System.out.println("digest " + FlatReplay.hex(NaiveReplay.digest(
                FlatReplay.replay(FlatReplay.loadStore(day, n)).summary())) + " (store)");
        System.out.println("digest " + FlatReplay.hex(NaiveReplay.digest(replay(day, n).summary())) + " (lookup)");
        System.out.println(Bench.run("naive replay", n, () -> NaiveReplay.replay(day).ticks));
        System.out.println(Bench.run("store replay", n, () -> FlatReplay.replay(FlatReplay.loadStore(day, n)).ticks));
        System.out.println(Bench.run("lookup replay", n, () -> replay(day, n).ticks));
    }
}
