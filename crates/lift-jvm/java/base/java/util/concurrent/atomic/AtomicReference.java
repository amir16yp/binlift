package java.util.concurrent.atomic;
public class AtomicReference<V> {
    private volatile V value;
    public AtomicReference() {}
    public AtomicReference(V v) { value = v; }
    public V get() { return value; }
    public void set(V v) { value = v; }
    public V getAndSet(V v) { V old = value; value = v; return old; }
    public boolean compareAndSet(V expect, V v) { if (value != expect) return false; value = v; return true; }
    public synchronized V updateAndGet(java.util.function.UnaryOperator<V> f) { return value = f.apply(value); }
    public String toString() { return String.valueOf(value); }
}
