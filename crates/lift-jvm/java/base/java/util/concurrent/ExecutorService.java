package java.util.concurrent;
public interface ExecutorService extends Executor, AutoCloseable {
    <T> Future<T> submit(Callable<T> work);
    Future<?> submit(Runnable work);
    void shutdown();
    java.util.List<Runnable> shutdownNow();
    boolean isShutdown();
    boolean isTerminated();
    boolean awaitTermination(long time, TimeUnit unit) throws InterruptedException;
    <T> java.util.List<Future<T>> invokeAll(java.util.Collection<? extends Callable<T>> work) throws InterruptedException;
    void close();
}
