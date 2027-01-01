package java.util.concurrent;
public class Executors {
    public static ExecutorService newFixedThreadPool(int n) { return new Pool(n); }
    public static ExecutorService newSingleThreadExecutor() { return new Pool(1); }
    public static ExecutorService newCachedThreadPool() { return new Pool(32); }
    public static ExecutorService newWorkStealingPool() { return new Pool(8); }
    public static ExecutorService newVirtualThreadPerTaskExecutor() { return new Pool(64); }
    public static ScheduledExecutorService newScheduledThreadPool(int n) { return new Pool(Math.max(n, 1)); }
    public static ScheduledExecutorService newSingleThreadScheduledExecutor() { return new Pool(1); }
}
