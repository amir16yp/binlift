package java.util;
/** The generator that the Java specification gives, so seeded programs repeat. */
public class Random {
    private long seed;
    private static long made = 8682522807148012L;
    public Random() { this(System.nanoTime() ^ (made *= 1181783497276652981L)); }
    public Random(long s) { setSeed(s); }
    public void setSeed(long s) { seed = (s ^ 0x5DEECE66DL) & ((1L << 48) - 1); }
    protected int next(int bits) {
        seed = (seed * 0x5DEECE66DL + 0xBL) & ((1L << 48) - 1);
        return (int) (seed >>> (48 - bits));
    }
    public int nextInt() { return next(32); }
    public int nextInt(int bound) {
        if (bound <= 0) throw new IllegalArgumentException("bound must be positive");
        if ((bound & -bound) == bound) return (int) ((bound * (long) next(31)) >> 31);
        int bits, v;
        do { bits = next(31); v = bits % bound; } while (bits - v + (bound - 1) < 0);
        return v;
    }
    public long nextLong() { return ((long) next(32) << 32) + next(32); }
    public boolean nextBoolean() { return next(1) != 0; }
    public float nextFloat() { return next(24) / (float) (1 << 24); }
    public double nextDouble() { return (((long) next(26) << 27) + next(27)) * 0x1.0p-53; }
    private double spare;
    private boolean has;
    public synchronized double nextGaussian() {
        if (has) { has = false; return spare; }
        double a, b, s;
        do { a = 2 * nextDouble() - 1; b = 2 * nextDouble() - 1; s = a * a + b * b; } while (s >= 1 || s == 0);
        double m = Math.sqrt(-2 * Math.log(s) / s);
        spare = b * m;
        has = true;
        return a * m;
    }
}
