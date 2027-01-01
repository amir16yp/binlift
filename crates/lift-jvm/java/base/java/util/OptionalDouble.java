package java.util;
public final class OptionalDouble {
    private final boolean present;
    private final double value;
    private OptionalDouble(boolean p, double v) { present = p; value = v; }
    public static OptionalDouble empty() { return new OptionalDouble(false, 0); }
    public static OptionalDouble of(double v) { return new OptionalDouble(true, v); }
    public boolean isPresent() { return present; }
    public boolean isEmpty() { return !present; }
    public double getAsDouble() { if (!present) throw new NoSuchElementException("No value present"); return value; }
    public double orElseThrow() { return getAsDouble(); }
    public double orElse(double other) { return present ? value : other; }
    public void ifPresent(java.util.function.DoubleConsumer f) { if (present) f.accept(value); }
    public String toString() { return present ? "OptionalDouble[" + value + "]" : "OptionalDouble.empty"; }
}
