package java.lang;
public class Object {
    public Object() {}
    public boolean equals(Object o) { return this == o; }
    public native int hashCode();
    public String toString() { return getClass().getName() + "@" + Integer.toHexString(hashCode()); }
    public final native Class<?> getClass();
    protected Object clone() throws CloneNotSupportedException { throw new CloneNotSupportedException(); }
    public final native void notify();
    public final native void notifyAll();
    private native void wait0(long millis);
    public final void wait() throws InterruptedException { wait(0); }
    public final void wait(long millis) throws InterruptedException {
        wait0(millis);
        if (Thread.interrupted()) throw new InterruptedException();
    }
}
