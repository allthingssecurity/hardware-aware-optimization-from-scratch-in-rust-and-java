import java.util.Arrays;

/**
 * Chapter 4: the same `if` as brisk's ch04_branch, in Java. A million
 * numbers from 0 to 255 (brisk's generator, seed "fennick", so the same
 * numbers and the same sum as the Rust program), added up when they are at
 * least 128: sorted, then shuffled. Two ways to write it: an `if`
 * statement, and the `? :` operator. The JIT chooses how to compile each.
 *
 *   java java/Branch.java                                (from the book's folder)
 *   java -XX:ConditionalMoveLimit=0 java/Branch.java     (C2 makes no selects)
 */
public class Branch {
    static final int N = 1 << 20;
    static final int LIMIT = 128;

    /** Add up the numbers that are at least LIMIT, with an if statement. */
    static long ifSum(int[] v) {
        long s = 0;
        for (int x : v) {
            if (x >= LIMIT) s += x;
        }
        return s;
    }

    /** The same sum, with the ? : operator. */
    static long ternarySum(int[] v) {
        long s = 0;
        for (int x : v) s += x >= LIMIT ? x : 0;
        return s;
    }

    /** brisk's generator (code/brisk/src/ticks.rs): FNV-1a of the seed word, then SplitMix64. */
    static final class Rng {
        long state;

        Rng(String seed) {
            long h = 0xcbf29ce484222325L;
            for (byte b : seed.getBytes(java.nio.charset.StandardCharsets.UTF_8)) {
                h ^= b & 0xff;
                h *= 0x100000001b3L;
            }
            state = h;
        }

        long next() {
            state += 0x9e3779b97f4a7c15L;
            long z = state;
            z = (z ^ (z >>> 30)) * 0xbf58476d1ce4e5b9L;
            z = (z ^ (z >>> 27)) * 0x94d049bb133111ebL;
            return z ^ (z >>> 31);
        }
    }

    public static void main(String[] args) {
        Rng rng = new Rng("fennick");
        int[] shuffled = new int[N];
        for (int i = 0; i < N; i++) {
            long r = rng.next();
            shuffled[i] = (int) Math.unsignedMultiplyHigh(r, 256L);
        }
        int[] sorted = shuffled.clone();
        Arrays.sort(sorted);
        System.out.println(Bench.jvm());
        long sum = ifSum(shuffled);
        boolean same = ternarySum(shuffled) == sum && ifSum(sorted) == sum && ternarySum(sorted) == sum;
        System.out.println(String.format("%,d numbers from 0 to 255, sum %d, the same from both loops: %s",
                N, sum, same ? "yes" : "NO"));
        System.out.println(Bench.run("if, sorted", N, () -> ifSum(sorted)));
        System.out.println(Bench.run("if, shuffled", N, () -> ifSum(shuffled)));
        System.out.println(Bench.run("? :, sorted", N, () -> ternarySum(sorted)));
        System.out.println(Bench.run("? :, shuffled", N, () -> ternarySum(shuffled)));
    }
}
