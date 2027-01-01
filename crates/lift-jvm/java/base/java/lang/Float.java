package java.lang;
public final class Float extends Number implements Comparable<Float> {
    private final float value;
    public Float(float v) { value = v; }
    public static Float valueOf(float v) { return new Float(v); }
    public float floatValue() { return value; }
    public int intValue() { return (int) value; } public long longValue() { return (long) value; } public double doubleValue() { return value; }
    public boolean equals(Object o) { return o instanceof Float && ((Float) o).value == value; }
    public int compareTo(Float o) { return compare(value, o.value); }
    public static int compare(float a, float b) { return a < b ? -1 : a > b ? 1 : 0; }
    public String toString() { return toString(value); }

    public static final float MAX_VALUE = 3.4028235e38f, MIN_VALUE = 1.4e-45f;
    public int hashCode() { return (int) value; }
    public static native String toString(float v);
    public static native int floatToIntBits(float v);
    public static native float intBitsToFloat(int b);
    public static boolean isNaN(float v) { return v != v; }
    public static boolean isInfinite(float v) { return v - v != 0 && v == v; }
    public static Float valueOf(String s) { return valueOf(parseFloat(s)); }
    public static float parseFloat(String s) { return (float) Double.parseDouble(s); }
    public static int hashCode(float v) { return floatToIntBits(v); }
    @SuppressWarnings("unchecked") public static final Class<Float> TYPE = (Class<Float>) Class.FLOAT;
}
