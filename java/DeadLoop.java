/**
 * Chapter 1, the trap in Java: two loops timed with Bench, as Tom first
 * wrote them. One adds 1 to a field, N times; the other adds 0, 1, 2, ...
 * into a local variable. Both results go to Bench.consume, so neither is
 * unused; the JIT may still find a shorter way to the same answer.
 *
 *   java java/DeadLoop.java                       (from the book's folder)
 *   java -Xint java/DeadLoop.java                 (the interpreter only)
 *   java -XX:+PrintCompilation java/DeadLoop.java (what the JIT compiled)
 */
public class DeadLoop {
    static final int N = 100_000_000;

    static long counter;

    /** Add 1 to a field, n times. */
    static long countField(int n) {
        for (int i = 0; i < n; i++) counter++;
        return counter;
    }

    /** Add 0 + 1 + ... + (n - 1) into a local variable. */
    static long sumLocal(int n) {
        long s = 0;
        for (int i = 0; i < n; i++) s += i;
        return s;
    }

    static void show(Bench.Report r) {
        System.out.println(r);
        StringBuilder b = new StringBuilder("runs in order, ns per op:");
        for (double ns : r.nsPerOp()) b.append(' ').append(Bench.fmt(ns));
        System.out.println(b);
    }

    public static void main(String[] args) {
        System.out.println(Bench.jvm());
        show(Bench.run("count into a field", N, () -> countField(N)));
        show(Bench.run("sum into a local", N, () -> sumLocal(N)));
        System.out.println("counter = " + counter + ", sum = " + sumLocal(N));
    }
}
