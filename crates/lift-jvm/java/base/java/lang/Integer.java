package java.lang;
public final class Integer extends Number implements Comparable<Integer> {
    private final int value;
    public Integer(int v) { value = v; }
    public static Integer valueOf(int v) { return new Integer(v); }
    public int intValue() { return value; }
    public long longValue() { return value; } public float floatValue() { return value; } public double doubleValue() { return value; }
    public boolean equals(Object o) { return o instanceof Integer && ((Integer) o).value == value; }
    public int compareTo(Integer o) { return compare(value, o.value); }
    public static int compare(int a, int b) { return a < b ? -1 : a > b ? 1 : 0; }
    public String toString() { return toString(value); }

    public static final int MAX_VALUE = 0x7fffffff, MIN_VALUE = 0x80000000;
    public int hashCode() { return value; }
    public static String toString(int v) { return Long.toString(v); }
    public static String toHexString(int v) { return Long.toHexString(v & 0xffffffffL); }
    public static String toBinaryString(int v) { String s = ""; do { s = (v & 1) + s; v >>>= 1; } while (v != 0); return s; }
    public static int parseInt(String s) { long v = Long.parseLong(s); if (v != (int) v) throw new NumberFormatException(s); return (int) v; }
    public static Integer valueOf(String s) { return valueOf(parseInt(s)); }
    public static String toString(int v, int radix) { return Long.toString(v, radix); }
    public static String toOctalString(int v) { return Long.toString(v & 0xffffffffL, 8); }
    public static int parseInt(String s, int radix) { long v = Long.parseLong(s, radix); if (v != (int) v) throw new NumberFormatException(s); return (int) v; }
    public static Integer valueOf(String s, int radix) { return valueOf(parseInt(s, radix)); }
    public static Integer decode(String s) { return valueOf(s.startsWith("#") ? parseInt(s.substring(1), 16) : s.startsWith("0x") ? parseInt(s.substring(2), 16) : parseInt(s)); }
    public static int bitCount(int v) { int n = 0; for (; v != 0; v &= v - 1) n++; return n; }
    public static int reverseBytes(int v) { return (v << 24) | ((v & 0xff00) << 8) | ((v >>> 8) & 0xff00) | (v >>> 24); }
    public static int highestOneBit(int v) { return v & (0x80000000 >>> numberOfLeadingZeros(v)); }
    public static int numberOfLeadingZeros(int v) { if (v == 0) return 32; int n = 0; while (v > 0) { v <<= 1; n++; } return n; }
    public static int numberOfTrailingZeros(int v) { if (v == 0) return 32; int n = 0; while ((v & 1) == 0) { v >>>= 1; n++; } return n; }
    public static int compareUnsigned(int a, int b) { return compare(a + MIN_VALUE, b + MIN_VALUE); }
    public static int signum(int v) { return v > 0 ? 1 : v < 0 ? -1 : 0; }
    public static int max(int a, int b) { return Math.max(a, b); }
    public static int min(int a, int b) { return Math.min(a, b); }
    public static int sum(int a, int b) { return a + b; }
    public static int hashCode(int v) { return v; }
    @SuppressWarnings("unchecked") public static final Class<Integer> TYPE = (Class<Integer>) Class.INT;
    public Integer(String s) { this(parseInt(s)); }
}
