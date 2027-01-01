package java.util;
public final class OptionalLong {
    private final boolean present;
    private final long value;
    private OptionalLong(boolean p, long v) { present = p; value = v; }
    public static OptionalLong empty() { return new OptionalLong(false, 0); }
    public static OptionalLong of(long v) { return new OptionalLong(true, v); }
    public boolean isPresent() { return present; }
    public boolean isEmpty() { return !present; }
    public long getAsLong() { if (!present) throw new NoSuchElementException("No value present"); return value; }
    public long orElseThrow() { return getAsLong(); }
    public long orElse(long other) { return present ? value : other; }
    public void ifPresent(java.util.function.LongConsumer f) { if (present) f.accept(value); }
    public String toString() { return present ? "OptionalLong[" + value + "]" : "OptionalLong.empty"; }
}
