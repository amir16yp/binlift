package java.lang;
public final class Boolean implements java.io.Serializable, Comparable<Boolean> {
    public static final Boolean TRUE = new Boolean(true), FALSE = new Boolean(false);
    private final boolean value;
    public Boolean(boolean v) { value = v; }
    public static Boolean valueOf(boolean v) { return v ? TRUE : FALSE; }
    public static boolean parseBoolean(String s) { return s != null && s.equalsIgnoreCase("true"); }
    public static String toString(boolean v) { return String.valueOf(v); }
    public static Boolean valueOf(String s) { return valueOf(parseBoolean(s)); }
    public static int compare(boolean a, boolean b) { return a == b ? 0 : a ? 1 : -1; }
    public boolean booleanValue() { return value; }
    public int compareTo(Boolean o) { return value == o.value ? 0 : value ? 1 : -1; }
    public boolean equals(Object o) { return o instanceof Boolean && ((Boolean) o).value == value; }
    public int hashCode() { return value ? 1231 : 1237; }
    public String toString() { return String.valueOf(value); }
    public static int hashCode(boolean v) { return v ? 1231 : 1237; }
    @SuppressWarnings("unchecked") public static final Class<Boolean> TYPE = (Class<Boolean>) Class.BOOLEAN;
}
