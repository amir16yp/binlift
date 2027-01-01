package java.lang;
public final class System {
    public static java.io.PrintStream out = new java.io.PrintStream(1);
    public static java.io.PrintStream err = new java.io.PrintStream(2);
    public static java.io.InputStream in = new java.io.Console();
    public static void setOut(java.io.PrintStream p) { out = p; }
    public static void setErr(java.io.PrintStream p) { err = p; }
    public static void setIn(java.io.InputStream s) { in = s; }
    private static java.util.Properties properties;
    public static java.util.Properties getProperties() {
        if (properties == null) {
            properties = new java.util.Properties();
            properties.setProperty("user.dir", ".");
            properties.setProperty("user.home", ".");
            properties.setProperty("user.name", "user");
            properties.setProperty("line.separator", "\n");
            properties.setProperty("file.separator", "/");
            properties.setProperty("path.separator", ":");
            properties.setProperty("os.name", "Mac OS X");
            properties.setProperty("java.version", "21");
        }
        return properties;
    }
    public static String getProperty(String k) { return getProperties().getProperty(k); }
    public static String getProperty(String k, String other) { return getProperties().getProperty(k, other); }
    public static String setProperty(String k, String v) { return (String) getProperties().setProperty(k, v); }
    public static String getenv(String k) { return null; }
    public static String lineSeparator() { return "\n"; }
    public static native long currentTimeMillis();
    public static long nanoTime() { return currentTimeMillis() * 1000000; }
    public static native void arraycopy(Object src, int from, Object dst, int to, int n);
    public static native void exit(int code);
    public static void gc() {}
    public static int identityHashCode(Object o) { return o == null ? 0 : Runtime.hash(o); }
    public static native void load(String path);
    public static native void loadLibrary(String name);
    /* For native code, which has values as their bits. */
    private static Object box(int type, long bits) {
        switch (type) {
            case 'Z': return Boolean.valueOf(bits != 0);
            case 'B': return Byte.valueOf((byte) bits);
            case 'C': return Character.valueOf((char) bits);
            case 'S': return Short.valueOf((short) bits);
            case 'I': return Integer.valueOf((int) bits);
            case 'F': return Float.valueOf(Float.intBitsToFloat((int) bits));
            case 'D': return Double.valueOf(Double.longBitsToDouble(bits));
            default: return Long.valueOf(bits);
        }
    }
    private static long bits(Object o) {
        if (o instanceof Boolean) return (Boolean) o ? 1 : 0;
        if (o instanceof Character) return (Character) o;
        if (o instanceof Float) return Float.floatToIntBits((Float) o) & 0xffffffffL;
        if (o instanceof Double) return Double.doubleToLongBits((Double) o);
        return ((Number) o).longValue();
    }
}
