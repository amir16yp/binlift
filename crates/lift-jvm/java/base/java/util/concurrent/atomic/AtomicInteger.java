package java.util.concurrent.atomic;
/** No other thread runs between a method's lines, which have no loops. */
public class AtomicInteger extends Number {
    private volatile int value;
    public AtomicInteger() {}
    public AtomicInteger(int v) { value = v; }
    public int get() { return value; }
    public void set(int v) { value = v; }
    public void lazySet(int v) { value = v; }
    public int getAndSet(int v) { int old = value; value = v; return old; }
    public boolean compareAndSet(int expect, int v) { if (value != expect) return false; value = v; return true; }
    public int getAndIncrement() { return value++; }
    public int getAndDecrement() { return value--; }
    public int incrementAndGet() { return ++value; }
    public int decrementAndGet() { return --value; }
    public int getAndAdd(int d) { int old = value; value += d; return old; }
    public int addAndGet(int d) { return value += d; }
    public synchronized int updateAndGet(java.util.function.IntUnaryOperator f) { return value = f.applyAsInt(value); }
    public synchronized int getAndUpdate(java.util.function.IntUnaryOperator f) { int old = value; value = f.applyAsInt(value); return old; }
    public int intValue() { return (int) value; }
    public long longValue() { return value; }
    public float floatValue() { return value; }
    public double doubleValue() { return value; }
    public String toString() { return String.valueOf(value); }
}
