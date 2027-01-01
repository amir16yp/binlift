package java.lang;
public final class Short extends Number implements Comparable<Short> {
    private final short value;
    public Short(short v) { value = v; }
    public static Short valueOf(short v) { return new Short(v); }
    public short shortValue() { return value; }
    public int intValue() { return value; } public long longValue() { return value; } public float floatValue() { return value; } public double doubleValue() { return value; }
    public boolean equals(Object o) { return o instanceof Short && ((Short) o).value == value; }
    public int compareTo(Short o) { return compare(value, o.value); }
    public static int compare(short a, short b) { return a < b ? -1 : a > b ? 1 : 0; }
    public String toString() { return toString(value); }

    public int hashCode() { return value; }
    public static String toString(short v) { return Long.toString(v); }
    @SuppressWarnings("unchecked") public static final Class<Short> TYPE = (Class<Short>) Class.SHORT;
}
