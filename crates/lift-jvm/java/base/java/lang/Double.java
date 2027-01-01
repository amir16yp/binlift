package java.lang;
public final class Double extends Number implements Comparable<Double> {
    private final double value;
    public Double(double v) { value = v; }
    public static Double valueOf(double v) { return new Double(v); }
    public double doubleValue() { return value; }
    public int intValue() { return (int) value; } public long longValue() { return (long) value; } public float floatValue() { return (float) value; }
    public boolean equals(Object o) { return o instanceof Double && ((Double) o).value == value; }
    public int compareTo(Double o) { return compare(value, o.value); }
    public static int compare(double a, double b) {
        if (a < b) return -1;
        if (a > b) return 1;
        long x = doubleToLongBits(a), y = doubleToLongBits(b);
        return x == y ? 0 : x < y ? -1 : 1;
    }
    public String toString() { return toString(value); }

    public static final double POSITIVE_INFINITY = 1.0 / 0, NEGATIVE_INFINITY = -1.0 / 0, NaN = 0.0 / 0;
    public static final double MAX_VALUE = 1.7976931348623157E308, MIN_VALUE = 4.9E-324;
    public int hashCode() { long b = doubleToLongBits(value); return (int) (b ^ (b >>> 32)); }
    public static native String toString(double v);
    public static native double parseDouble(String s);
    public static boolean isNaN(double v) { return v != v; }
    public static int hashCode(double v) { long b = doubleToLongBits(v); return (int) (b ^ b >>> 32); }
    public static boolean isInfinite(double v) { return v == POSITIVE_INFINITY || v == NEGATIVE_INFINITY; }
    public static boolean isFinite(double v) { return v - v == 0; }
    public boolean isNaN() { return value != value; }
    public static native long doubleToLongBits(double v);
    public static long doubleToRawLongBits(double v) { return doubleToLongBits(v); }
    public static native double longBitsToDouble(long b);
    public static Double valueOf(String s) { return valueOf(parseDouble(s)); }
    public static double sum(double a, double b) { return a + b; }
    public static double max(double a, double b) { return Math.max(a, b); }
    public static double min(double a, double b) { return Math.min(a, b); }
    @SuppressWarnings("unchecked") public static final Class<Double> TYPE = (Class<Double>) Class.DOUBLE;
}
