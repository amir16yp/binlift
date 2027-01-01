package java.lang;
public final class Runtime {
    private static final Runtime ONE = new Runtime();
    static native int hash(Object o);
    public static Runtime getRuntime() { return ONE; }
    public int availableProcessors() { return 1; }
    public long totalMemory() { return 1L << 28; }
    public long freeMemory() { return 1L << 27; }
    public long maxMemory() { return 1L << 31; }
    public void gc() {}
    public void exit(int code) { System.exit(code); }
    public void addShutdownHook(Thread t) {}
}
