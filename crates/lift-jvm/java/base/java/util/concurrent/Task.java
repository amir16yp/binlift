package java.util.concurrent;
class Task<V> implements ScheduledFuture<V>, Runnable {
    final Callable<V> work;
    long due, period;
    boolean fixedDelay, done, cancelled;
    V result;
    Throwable failure;
    Task(Callable<V> w) { work = w; }
    public void run() {
        if (cancelled) return;
        try { result = work.call(); }
        catch (Throwable t) { failure = t; }
        if (period == 0 || failure != null) finish();
    }
    synchronized void finish() { done = true; notifyAll(); }
    public synchronized V get() throws InterruptedException, ExecutionException {
        while (!done) wait();
        if (cancelled) throw new CancellationException();
        if (failure != null) throw new ExecutionException(failure);
        return result;
    }
    public synchronized V get(long time, TimeUnit unit) throws InterruptedException, ExecutionException, TimeoutException {
        long until = System.currentTimeMillis() + unit.toMillis(time);
        while (!done && System.currentTimeMillis() < until) wait(Math.max(1, until - System.currentTimeMillis()));
        if (!done) throw new TimeoutException();
        return get();
    }
    public boolean isDone() { return done; }
    public boolean cancel(boolean interrupt) { if (done) return false; cancelled = true; finish(); return true; }
    public boolean isCancelled() { return cancelled; }
}
