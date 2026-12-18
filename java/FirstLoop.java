/**
 * The first Java program of the book: time a loop over 10 million longs,
 * then a loop that makes a new object for every element, and print the
 * time per element and the bytes each element cost.
 *
 *   java java/FirstLoop.java          (from the book's folder; JDK 25)
 *
 * Bench (java/Bench.java, beside this file) warms each loop up, times 7
 * runs and reads the thread's allocated-bytes counter around them.
 */
public class FirstLoop {
    static final int N = 10_000_000;

    /** A plain sum: no object made, so 0 bytes an element. */
    static long sum(long[] a) {
        long s = 0;
        for (long v : a) s += v;
        return s;
    }

    /** The same numbers boxed: each Long kept in an array, so it must exist. */
    static long boxAll(long[] a, Long[] out) {
        for (int i = 0; i < a.length; i++) out[i] = Long.valueOf(a[i]);
        return out[a.length - 1];
    }

    public static void main(String[] args) {
        System.out.println(Bench.jvm());
        long[] a = new long[N];
        for (int i = 0; i < N; i++) a[i] = 1_000 + i;
        Long[] boxes = new Long[N];
        System.out.println(Bench.run("sum of long[]", N, () -> sum(a)));
        System.out.println(Bench.run("box into Long[]", N, () -> boxAll(a, boxes)));
    }
}
