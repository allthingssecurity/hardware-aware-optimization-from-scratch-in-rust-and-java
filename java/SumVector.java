// run: java --add-modules jdk.incubator.vector java/SumVector.java
import jdk.incubator.vector.FloatVector;
import jdk.incubator.vector.VectorOperators;
import jdk.incubator.vector.VectorSpecies;

/**
 * Chapter 5: Tom's sums. 16,384 floats (64 KiB) summed in the order
 * written, with four running totals, and with the Vector API, one vector
 * total and four; then an int sum, which the JIT may reorder; then where
 * a float sum stops counting.
 *
 * The Vector API is still incubating in JDK 25 (JEP 508), so the module
 * must be named on the command line, and the JVM prints a warning:
 *
 *   java --add-modules jdk.incubator.vector java/SumVector.java
 *
 * (from the book's folder).
 */
public class SumVector {
    /** The widest float vector this machine has: 4 lanes of 32 bits with NEON. */
    static final VectorSpecies<Float> F = FloatVector.SPECIES_PREFERRED;

    static float inOrder(float[] a) {
        float s = 0;
        for (float x : a) s += x;
        return s;
    }

    static float four(float[] a) {
        float s0 = 0, s1 = 0, s2 = 0, s3 = 0;
        int i = 0;
        for (; i + 4 <= a.length; i += 4) {
            s0 += a[i];
            s1 += a[i + 1];
            s2 += a[i + 2];
            s3 += a[i + 3];
        }
        for (; i < a.length; i++) s0 += a[i];
        return (s0 + s1) + (s2 + s3);
    }

    static float vector1(float[] a) {
        FloatVector acc = FloatVector.zero(F);
        int i = 0;
        for (; i < F.loopBound(a.length); i += F.length()) {
            acc = acc.add(FloatVector.fromArray(F, a, i));
        }
        float s = acc.reduceLanes(VectorOperators.ADD);
        for (; i < a.length; i++) s += a[i];
        return s;
    }

    static float vector4(float[] a) {
        int n = F.length(), i = 0;
        FloatVector a0 = FloatVector.zero(F), a1 = a0, a2 = a0, a3 = a0;
        for (; i + 4 * n <= a.length; i += 4 * n) {
            a0 = a0.add(FloatVector.fromArray(F, a, i));
            a1 = a1.add(FloatVector.fromArray(F, a, i + n));
            a2 = a2.add(FloatVector.fromArray(F, a, i + 2 * n));
            a3 = a3.add(FloatVector.fromArray(F, a, i + 3 * n));
        }
        float s = a0.add(a1).add(a2.add(a3)).reduceLanes(VectorOperators.ADD);
        for (; i < a.length; i++) s += a[i];
        return s;
    }

    static int intSum(int[] a) {
        int s = 0;
        for (int x : a) s += x;
        return s;
    }

    interface FloatSum {
        float sum(float[] a);
    }

    static final int N = 16_384, ROUNDS = 4000;

    static Bench.Report time(String name, float[] a, FloatSum f) {
        return Bench.run(name, (long) N * ROUNDS, () -> {
            float s = 0;
            for (int r = 0; r < ROUNDS; r++) s += f.sum(a);
            return Float.floatToIntBits(s);
        });
    }

    public static void main(String[] args) {
        System.out.println(Bench.jvm());
        System.out.println("species: " + F);
        float[] a = new float[N];
        int[] b = new int[N];
        for (int i = 0; i < N; i++) {
            a[i] = (i % 7) * 0.5f;
            b[i] = i % 7;
        }
        System.out.println("sums: " + inOrder(a) + " " + four(a) + " " + vector1(a) + " "
                + vector4(a) + ", int sum " + intSum(b));
        System.out.println(time("float, in order", a, SumVector::inOrder));
        System.out.println(time("float, 4 running totals", a, SumVector::four));
        System.out.println(time("float, Vector API, 1 vector total", a, SumVector::vector1));
        System.out.println(time("float, Vector API, 4 vector totals", a, SumVector::vector4));
        System.out.println(Bench.run("int, in order", (long) N * ROUNDS, () -> {
            long s = 0;
            for (int r = 0; r < ROUNDS; r++) s += intSum(b);
            return s;
        }));
        int big = 1 << 26;
        float[] t = new float[big];
        for (int i = 0; i < big; i++) t[i] = (i % 7) * 0.5f;
        System.out.printf("%,d floats: in order %.1f, 4 running totals %.1f,"
                + " 4 vector totals %.1f%n", big, inOrder(t), four(t), vector4(t));
    }
}
