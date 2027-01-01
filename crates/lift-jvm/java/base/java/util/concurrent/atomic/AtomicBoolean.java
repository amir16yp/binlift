package java.util.concurrent.atomic;
public class AtomicBoolean {
    private volatile boolean value;
    public AtomicBoolean() {}
    public AtomicBoolean(boolean v) { value = v; }
    public boolean get() { return value; }
    public void set(boolean v) { value = v; }
    public boolean getAndSet(boolean v) { boolean old = value; value = v; return old; }
    public boolean compareAndSet(boolean expect, boolean v) { if (value != expect) return false; value = v; return true; }
    public String toString() { return String.valueOf(value); }
}
