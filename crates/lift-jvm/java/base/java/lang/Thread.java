package java.lang;
/** One thread runs at a time: they take turns when one sleeps, waits or loops. */
public class Thread implements Runnable {
    // The runtime reads the first two.
    private boolean interrupted;
    private boolean daemon;
    private boolean started, alive;
    private Runnable target;
    private String name;
    private static int made;
    private static Thread first;
    public static final int MIN_PRIORITY = 1, NORM_PRIORITY = 5, MAX_PRIORITY = 10;
    public Thread() { this((Runnable) null, "Thread-" + made++); }
    public Thread(Runnable r) { this(r, "Thread-" + made++); }
    public Thread(String n) { this((Runnable) null, n); }
    public Thread(Runnable r, String n) { target = r; name = n; }
    public void run() { if (target != null) target.run(); }
    public synchronized void start() {
        if (started) throw new IllegalStateException("the thread was started already");
        started = alive = true;
        start0(this);
    }
    private static native void start0(Thread t);
    private static native void sleep0(long millis);
    public static native Thread currentThread();
    static Thread mainThread() { if (first == null) { first = new Thread((Runnable) null, "main"); first.started = first.alive = true; } return first; }
    static void runThread(Thread t) {
        try { t.run(); }
        finally {
            synchronized (t) { t.alive = false; t.notifyAll(); }
        }
    }
    static void uncaught(Thread t, Throwable e) {
        System.err.print("Exception in thread \"" + (t == null ? "main" : t.name) + "\" ");
        e.printStackTrace();
    }
    public static void sleep(long millis) throws InterruptedException {
        Thread t = currentThread();
        long until = System.currentTimeMillis() + millis;
        do {
            if (t.interrupted) { t.interrupted = false; throw new InterruptedException("sleep interrupted"); }
            long left = until - System.currentTimeMillis();
            sleep0(Math.max(0, Math.min(left, 10)));
        } while (System.currentTimeMillis() < until);
    }
    public static void sleep(long millis, int nanos) throws InterruptedException { sleep(millis); }
    public static void yield() { sleep0(0); }
    public static void onSpinWait() { sleep0(0); }
    public void join() throws InterruptedException { while (alive) sleep(1); }
    public void join(long millis) throws InterruptedException {
        long until = System.currentTimeMillis() + millis;
        while (alive && (millis == 0 || System.currentTimeMillis() < until)) sleep(1);
    }
    public void interrupt() { interrupted = true; }
    public boolean isInterrupted() { return interrupted; }
    public static boolean interrupted() { Thread t = currentThread(); boolean was = t.interrupted; t.interrupted = false; return was; }
    public boolean isAlive() { return alive; }
    public void setDaemon(boolean d) { daemon = d; }
    public boolean isDaemon() { return daemon; }
    public void setPriority(int p) {}
    public void setName(String n) { name = n; }
    public String getName() { return name; }
    public static void dumpStack() { new Exception("Stack trace").printStackTrace(); }
    private static UncaughtExceptionHandler fallback;
    public static void setDefaultUncaughtExceptionHandler(UncaughtExceptionHandler h) { fallback = h; }
    public static UncaughtExceptionHandler getDefaultUncaughtExceptionHandler() { return fallback; }
    public interface UncaughtExceptionHandler { void uncaughtException(Thread t, Throwable e); }
    public Thread(ThreadGroup group, Runnable r, String n) { this(r, n); }
    public Thread(ThreadGroup group, String n) { this((Runnable) null, n); }
    public final ThreadGroup getThreadGroup() { return null; }
    public ClassLoader getContextClassLoader() { return ClassLoader.getSystemClassLoader(); }
    public void setContextClassLoader(ClassLoader l) {}
    public StackTraceElement[] getStackTrace() { return new StackTraceElement[0]; }
    public long getId() { return System.identityHashCode(this); }
}
