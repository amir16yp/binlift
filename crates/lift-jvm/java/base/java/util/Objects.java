package java.util;
public final class Objects {
    public static boolean equals(Object a, Object b) { return a == b || a != null && a.equals(b); }
    public static int hashCode(Object o) { return o == null ? 0 : o.hashCode(); }
    public static int hash(Object... v) { int h = 1; for (Object o : v) h = 31 * h + hashCode(o); return h; }
    public static <T> T requireNonNull(T o) { if (o == null) throw new NullPointerException(); return o; }
    public static <T> T requireNonNull(T o, String m) { if (o == null) throw new NullPointerException(m); return o; }
    public static <T> T requireNonNullElse(T o, T other) { return o != null ? o : requireNonNull(other); }
    public static boolean isNull(Object o) { return o == null; }
    public static boolean nonNull(Object o) { return o != null; }
    public static String toString(Object o) { return String.valueOf(o); }
    public static String toString(Object o, String other) { return o != null ? o.toString() : other; }
}
