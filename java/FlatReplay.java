import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Locale;

/**
 * Chapter 3: Tom's replay with no object per tick. The day's text becomes
 * one String; each field is read where it lies in it (Integer.parseInt with
 * a start and an end, no new String); the symbol becomes its number; the
 * ticks go into a store; the eight books and statistics are arrays of
 * eight. Two stores, holding the same ticks:
 *   - Tick[]: an array of references to Tick objects (an object a tick);
 *   - Store: one array a field, the four the replay reads (hot) apart
 *     from the two it does not (cold).
 * NaiveReplay (beside this file) is the control, timed in the same run:
 * its naive replay (chapter 1) and its in-place one (chapter 2).
 *
 *   java java/FlatReplay.java code/day.txt          (from the book's folder)
 */
public class FlatReplay {
    static final String[] SYMBOLS = NaiveReplay.SYMBOLS;

    /** One tick as an object: what an array of structs is in Java today. */
    record Tick(int seq, long tsNs, byte sym, byte side, int price, int qty) {}

    /** The day as a struct of arrays. */
    static final class Store {
        final byte[] sym, side;    // hot: read for every tick
        final int[] price, qty;
        final int[] seq;           // cold: kept, not read by the replay
        final long[] tsNs;
        int n;

        Store(int capacity) {
            sym = new byte[capacity];
            side = new byte[capacity];
            price = new int[capacity];
            qty = new int[capacity];
            seq = new int[capacity];
            tsNs = new long[capacity];
        }

        void add(int s, long ts, int y, byte d, int p, int q) {
            sym[n] = (byte) y;
            side[n] = d;
            price[n] = p;
            qty[n] = q;
            seq[n] = s;
            tsNs[n] = ts;
            n++;
        }
    }

    /** Where each parsed tick goes. */
    interface Sink {
        void add(int seq, long tsNs, int sym, byte side, int price, int qty);
    }

    /** Parse every tick line of the day, reading each field in place. */
    static void parse(String s, Sink out) {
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

    /** The instrument's number in SYMBOLS, comparing in place. */
    static int symbol(String s, int from, int to) {
        for (int k = 0; k < SYMBOLS.length; k++) {
            if (to - from == SYMBOLS[k].length() && s.startsWith(SYMBOLS[k], from)) return k;
        }
        throw new IllegalArgumentException("unknown symbol " + s.substring(from, to));
    }

    /** The eight books and statistics, by instrument number. */
    static final class Ledger {
        long ticks, quotes, crossed;
        final long[] bid = new long[8], ask = new long[8];
        final long[] trades = new long[8], volume = new long[8], notional = new long[8];
        final long[] low = new long[8], high = new long[8];

        void apply(int sym, byte side, int price, int qty) {
            ticks++;
            if (side == 'B' || side == 'A') {
                quotes++;
                if (side == 'B') bid[sym] = price;
                else ask[sym] = price;
                if (bid[sym] > 0 && ask[sym] > 0 && bid[sym] >= ask[sym]) crossed++;
            } else if (side == 'T') {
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
                b.bid = bid[k];
                b.ask = ask[k];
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

    static String text(byte[] day) {
        return new String(day, StandardCharsets.ISO_8859_1);
    }

    static Tick[] loadObjects(byte[] day, int n) {
        Tick[] ticks = new Tick[n];
        int[] k = {0};
        parse(text(day), (s, ts, y, d, p, q) -> ticks[k[0]++] = new Tick(s, ts, (byte) y, d, p, q));
        return ticks;
    }

    static Store loadStore(byte[] day, int n) {
        Store store = new Store(n);
        parse(text(day), store::add);
        return store;
    }

    static Ledger replay(Tick[] ticks) {
        Ledger l = new Ledger();
        for (Tick t : ticks) l.apply(t.sym(), t.side(), t.price(), t.qty());
        return l;
    }

    static Ledger replay(Store s) {
        Ledger l = new Ledger();
        for (int i = 0; i < s.n; i++) l.apply(s.sym[i], s.side[i], s.price[i], s.qty[i]);
        return l;
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 1) {
            System.err.println("usage: java java/FlatReplay.java FILE (a text file from brisk gen --text)");
            System.exit(1);
        }
        if (System.getProperty("brisk.warmup") == null && System.getenv("BRISK_WARMUP") == null) {
            System.setProperty("brisk.warmup", "20");
        }
        byte[] day = Files.readAllBytes(Path.of(args[0]));
        int n = (int) NaiveReplay.countTicks(day);
        System.out.println(Bench.jvm());
        for (String[] r : new String[][] {
                {"naive", hex(NaiveReplay.digest(NaiveReplay.replay(day)))},
                {"in place", hex(NaiveReplay.digest(NaiveReplay.replayInPlace(day)))},
                {"Tick[]", hex(NaiveReplay.digest(replay(loadObjects(day, n)).summary()))},
                {"store", hex(NaiveReplay.digest(replay(loadStore(day, n)).summary()))}}) {
            System.out.println("digest " + r[1] + " (" + r[0] + ")");
        }
        System.out.println(Bench.run("naive replay", n, () -> NaiveReplay.replay(day).ticks));
        System.out.println(Bench.run("in-place replay", n, () -> NaiveReplay.replayInPlace(day).ticks));
        System.out.println(Bench.run("Tick[] replay", n, () -> replay(loadObjects(day, n)).ticks));
        System.out.println(Bench.run("store replay", n, () -> replay(loadStore(day, n)).ticks));
        Tick[] objects = loadObjects(day, n);
        Store store = loadStore(day, n);
        System.out.println(Bench.run("pass over Tick[]", n, () -> replay(objects).ticks));
        System.out.println(Bench.run("pass over store", n, () -> replay(store).ticks));
    }

    static String hex(long digest) {
        return String.format(Locale.ROOT, "%016x", digest);
    }
}
