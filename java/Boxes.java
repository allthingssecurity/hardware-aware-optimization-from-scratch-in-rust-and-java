import java.util.Random;

/**
 * Chapter 3: where Java keeps a number. The bytes each object costs, read
 * from the JVM's own allocated-bytes counter (Bench), and the same
 * 4,000,000 prices summed from a long[], from a Long[] in the order the
 * Longs were made, and from the same Long[] shuffled.
 *
 *   java java/Boxes.java                               (from the book's folder)
 *   java -XX:+UseCompactObjectHeaders java/Boxes.java  (JDK 25: 8-byte headers)
 *   java -XX:-DoEscapeAnalysis java/Boxes.java         (box and drop allocates)
 *
 * The prices start at 1,000,000: Long.valueOf hands out shared, ready-made
 * Longs for -128 to 127, and those would hide the cost of making new ones.
 */
public class Boxes {
    static final int N = 4_000_000;

    /** One new Object per slot: an object with no fields at all. */
    static long objects(Object[] out) {
        for (int i = 0; i < out.length; i++) out[i] = new Object();
        return out.length;
    }

    /** Box every price into a Long and keep it in the array. */
    static long boxAll(long[] prices, Long[] out) {
        for (int i = 0; i < prices.length; i++) out[i] = prices[i];
        return out[prices.length - 1];
    }

    /** Box every price into a Long that never leaves this method. */
    static long boxAndDrop(long[] prices) {
        long s = 0;
        for (long p : prices) {
            Long boxed = p;
            s += boxed.hashCode();
        }
        return s;
    }

    static long sum(long[] prices) {
        long s = 0;
        for (long p : prices) s += p;
        return s;
    }

    static long sum(Long[] prices) {
        long s = 0;
        for (Long p : prices) s += p;
        return s;
    }

    public static void main(String[] args) {
        System.out.println(Bench.jvm());
        long[] prices = new long[N];
        for (int i = 0; i < N; i++) prices[i] = 1_000_000L + i;
        System.out.println(Bench.run("new long[4,000,000]", N, () -> new long[N].length));
        System.out.println(Bench.run("new Long[4,000,000]", N, () -> new Long[N].length));
        Object[] objs = new Object[N];
        System.out.println(Bench.run("new Object()", N, () -> objects(objs)));
        Long[] boxes = new Long[N];
        System.out.println(Bench.run("box into Long[]", N, () -> boxAll(prices, boxes)));
        System.out.println(Bench.run("box and drop", N, () -> boxAndDrop(prices)));
        System.out.println(Bench.run("sum long[]", N, () -> sum(prices)));
        System.out.println(Bench.run("sum Long[], in order", N, () -> sum(boxes)));
        // Fisher-Yates, seeded: the same shuffle on every run.
        Random r = new Random(42);
        for (int i = N - 1; i > 0; i--) {
            int j = r.nextInt(i + 1);
            Long t = boxes[i];
            boxes[i] = boxes[j];
            boxes[j] = t;
        }
        System.out.println(Bench.run("sum Long[], shuffled", N, () -> sum(boxes)));
        boolean same = sum(boxes) == sum(prices);
        System.out.println("sum " + sum(prices) + " every time: " + (same ? "yes" : "NO"));
    }
}
