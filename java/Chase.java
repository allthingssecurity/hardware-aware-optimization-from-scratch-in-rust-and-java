/**
 * The latency staircase in Java: the same pointer chase as brisk's
 * (one node every 128 bytes, a shuffled single loop), in an int[].
 *
 *   java java/Chase.java            (from the book's folder; JDK 25)
 */
public class Chase {
    static final int SPACING = 32; // ints: 32 × 4 = 128 bytes

    /** next[i] holds the index of the next node. */
    static int[] walk(long bytes, boolean shuffled, long seed) {
        int nodes = (int) Math.max(1, bytes / 128);
        int[] order = new int[nodes];
        for (int i = 0; i < nodes; i++) order[i] = i;
        java.util.SplittableRandom r = new java.util.SplittableRandom(seed);
        if (shuffled) {
            for (int i = nodes - 1; i >= 2; i--) {
                int j = 1 + r.nextInt(i);
                int t = order[i]; order[i] = order[j]; order[j] = t;
            }
        }
        int[] next = new int[nodes * SPACING];
        for (int i = 0; i < nodes; i++) {
            next[order[i] * SPACING] = order[(i + 1) % nodes] * SPACING;
        }
        return next;
    }

    static long chase(int[] next, long steps) {
        int i = 0;
        for (long s = 0; s < steps; s++) i = next[i];
        return i;
    }

    static String label(long b) {
        return b >= (1 << 20) ? (b >> 20) + " MiB" : (b >> 10) + " KiB";
    }

    public static void main(String[] args) {
        System.out.println(Bench.jvm());
        long[] sizes = {16 << 10, 64 << 10, 128 << 10, 192 << 10, 512 << 10, 1 << 20, 4 << 20,
                8 << 20, 16 << 20, 32 << 20, 64 << 20, 128 << 20, 256L << 20};
        for (long b : sizes) {
            int[] next = walk(b, true, 42);
            long steps = b > (16 << 20) ? 2 << 20 : 8 << 20;
            System.out.println(Bench.run("chase " + label(b), steps, () -> chase(next, steps)));
        }
        int[] inOrder = walk(256L << 20, false, 42);
        long steps = 2 << 20;
        System.out.println(Bench.run("chase 256 MiB in order", steps, () -> chase(inOrder, steps)));
    }
}
