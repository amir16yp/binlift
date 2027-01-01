package java.lang;
public final class Long extends Number implements Comparable<Long> {
    private final long value;
    public Long(long v) { value = v; }
    public static Long valueOf(long v) { return new Long(v); }
    public long longValue() { return value; }
    public int intValue() { return (int) value; } public float floatValue() { return value; } public double doubleValue() { return value; }
    public boolean equals(Object o) { return o instanceof Long && ((Long) o).value == value; }
    public int compareTo(Long o) { return compare(value, o.value); }
    public static int compare(long a, long b) { return a < b ? -1 : a > b ? 1 : 0; }
    public String toString() { return toString(value); }

    public static final long MAX_VALUE = 0x7fffffffffffffffL, MIN_VALUE = 0x8000000000000000L;
    public int hashCode() { return (int) (value ^ (value >>> 32)); }
    public static String toString(long v) {
        if (v == MIN_VALUE) return "-9223372036854775808";
        char[] c = new char[20];
        int at = 20;
        boolean minus = v < 0;
        if (minus) v = -v;
        do { c[--at] = (char) (48 + v % 10); v /= 10; } while (v != 0);
        if (minus) c[--at] = (char) 45;
        return new String(c, at, 20 - at);
    }
    public static String toHexString(long v) {
        char[] c = new char[16];
        int at = 16;
        do { int d = (int) v & 15; c[--at] = (char) (d < 10 ? 48 + d : 87 + d); v >>>= 4; } while (v != 0);
        return new String(c, at, 16 - at);
    }
    public static String toString(long v, int radix) {
        if (radix == 10) return toString(v);
        StringBuilder b = new StringBuilder();
        boolean minus = v < 0;
        if (!minus) v = -v;
        do { int d = (int) -(v % radix); b.append((char) (d < 10 ? '0' + d : 'a' + d - 10)); v /= radix; } while (v != 0);
        if (minus) b.append('-');
        return b.reverse().toString();
    }
    public static long parseLong(String s, int radix) {
        int i = 0, n = s.length();
        boolean minus = n > 0 && s.charAt(0) == '-';
        if (minus || n > 0 && s.charAt(0) == '+') i++;
        if (i == n) throw new NumberFormatException("For input string: \"" + s + "\"");
        long v = 0;
        for (; i < n; i++) {
            int d = Character.digit(s.charAt(i), radix);
            if (d < 0) throw new NumberFormatException("For input string: \"" + s + "\"");
            v = v * radix + d;
        }
        return minus ? -v : v;
    }
    public static Long valueOf(String s) { return valueOf(parseLong(s)); }
    public static long sum(long a, long b) { return a + b; }
    public static long max(long a, long b) { return Math.max(a, b); }
    public static long min(long a, long b) { return Math.min(a, b); }
    public static long parseLong(String s) {
        int i = 0, n = s.length();
        boolean minus = n > 0 && s.charAt(0) == 45;
        if (minus || n > 0 && s.charAt(0) == 43) i++;
        if (i == n) throw new NumberFormatException("For input string: \"" + s + "\"");
        long v = 0;
        for (; i < n; i++) {
            int d = s.charAt(i) - 48;
            if (d < 0 || d > 9) throw new NumberFormatException("For input string: \"" + s + "\"");
            v = v * 10 + d;
        }
        return minus ? -v : v;
    }
    public static int hashCode(long v) { return (int) (v ^ v >>> 32); }
    @SuppressWarnings("unchecked") public static final Class<Long> TYPE = (Class<Long>) Class.LONG;
}
