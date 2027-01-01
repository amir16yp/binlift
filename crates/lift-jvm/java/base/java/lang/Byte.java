package java.lang;
public final class Byte extends Number implements Comparable<Byte> {
    private final byte value;
    public Byte(byte v) { value = v; }
    public static Byte valueOf(byte v) { return new Byte(v); }
    public byte byteValue() { return value; }
    public int intValue() { return value; } public long longValue() { return value; } public float floatValue() { return value; } public double doubleValue() { return value; }
    public boolean equals(Object o) { return o instanceof Byte && ((Byte) o).value == value; }
    public int compareTo(Byte o) { return compare(value, o.value); }
    public static int compare(byte a, byte b) { return a < b ? -1 : a > b ? 1 : 0; }
    public String toString() { return toString(value); }

    public int hashCode() { return value; }
    public static String toString(byte v) { return Long.toString(v); }
    @SuppressWarnings("unchecked") public static final Class<Byte> TYPE = (Class<Byte>) Class.BYTE;
    public static byte parseByte(String s) { int v = Integer.parseInt(s); if (v < -128 || v > 127) throw new NumberFormatException("Value out of range: " + s); return (byte) v; }
    public static byte parseByte(String s, int radix) { int v = Integer.parseInt(s, radix); if (v < -128 || v > 127) throw new NumberFormatException("Value out of range: " + s); return (byte) v; }
}
