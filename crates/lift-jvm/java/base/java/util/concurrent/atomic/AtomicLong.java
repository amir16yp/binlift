package java.util.concurrent.atomic;
/** No other thread runs between a method's lines, which have no loops. */
public class AtomicLong extends Number {
    private volatile long value;
    public AtomicLong() {}
    public AtomicLong(long v) { value = v; }
    public long get() { return value; }
    public void set(long v) { value = v; }
    public void lazySet(long v) { value = v; }
    public long getAndSet(long v) { long old = value; value = v; return old; }
    public boolean compareAndSet(long expect, long v) { if (value != expect) return false; value = v; return true; }
    public long getAndIncrement() { return value++; }
    public long getAndDecrement() { return value--; }
    public long incrementAndGet() { return ++value; }
    public long decrementAndGet() { return --value; }
    public long getAndAdd(long d) { long old = value; value += d; return old; }
    public long addAndGet(long d) { return value += d; }
    public synchronized long updateAndGet(java.util.function.LongUnaryOperator f) { return value = f.applyAsLong(value); }
    public synchronized long getAndUpdate(java.util.function.LongUnaryOperator f) { long old = value; value = f.applyAsLong(value); return old; }
    public int intValue() { return (int) value; }
    public long longValue() { return value; }
    public float floatValue() { return value; }
    public double doubleValue() { return value; }
    public String toString() { return String.valueOf(value); }
}
