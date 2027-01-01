package java.util.concurrent;
/** Threads that take work from one queue, kept in order of when it is due. */
class Pool implements ScheduledExecutorService {
    private final java.util.ArrayList<Task<?>> queue = new java.util.ArrayList<>();
    private final int most;
    private int threads, idle;
    private boolean shut;
    Pool(int most) { this.most = most; }
    private synchronized void add(Task<?> t) {
        if (shut) throw new IllegalStateException("the executor was shut down");
        int at = queue.size();
        while (at > 0 && queue.get(at - 1).due > t.due) at--;
        queue.add(at, t);
        if (idle == 0 && threads < most) {
            threads++;
            new Thread(this::work).start();
        }
        notifyAll();
    }
    private synchronized Task<?> take() throws InterruptedException {
        while (true) {
            long now = System.currentTimeMillis();
            if (!queue.isEmpty() && queue.get(0).due <= now) return queue.remove(0);
            if (shut && queue.isEmpty()) { threads--; notifyAll(); return null; }
            idle++;
            wait(queue.isEmpty() ? 0 : queue.get(0).due - now);
            idle--;
        }
    }
    private void work() {
        try {
            for (Task<?> t; (t = take()) != null;) {
                t.run();
                if (t.period != 0 && !t.done && !shut) {
                    t.due = t.fixedDelay ? System.currentTimeMillis() + t.period : t.due + t.period;
                    add(t);
                }
            }
        } catch (InterruptedException e) {
            synchronized (this) { threads--; notifyAll(); }
        }
    }
    public void execute(Runnable r) { submit(r); }
    public <T> Future<T> submit(Callable<T> work) { Task<T> t = new Task<>(work); add(t); return t; }
    public Future<?> submit(Runnable r) { return submit(() -> { r.run(); return null; }); }
    private ScheduledFuture<?> later(Runnable r, long delay, long period, boolean fixed, TimeUnit unit) {
        Task<Object> t = new Task<>(() -> { r.run(); return null; });
        t.due = System.currentTimeMillis() + unit.toMillis(delay);
        t.period = unit.toMillis(period);
        t.fixedDelay = fixed;
        add(t);
        return t;
    }
    public ScheduledFuture<?> schedule(Runnable r, long delay, TimeUnit u) { return later(r, delay, 0, false, u); }
    public ScheduledFuture<?> scheduleAtFixedRate(Runnable r, long delay, long period, TimeUnit u) { return later(r, delay, period, false, u); }
    public ScheduledFuture<?> scheduleWithFixedDelay(Runnable r, long delay, long period, TimeUnit u) { return later(r, delay, period, true, u); }
    public synchronized void shutdown() {
        shut = true;
        queue.removeIf(t -> t.period != 0);
        notifyAll();
    }
    public synchronized java.util.List<Runnable> shutdownNow() {
        java.util.ArrayList<Runnable> left = new java.util.ArrayList<>();
        left.addAll(queue);
        queue.clear();
        shutdown();
        return left;
    }
    public boolean isShutdown() { return shut; }
    public boolean isTerminated() { return shut && threads == 0; }
    public synchronized boolean awaitTermination(long time, TimeUnit unit) throws InterruptedException {
        long until = System.currentTimeMillis() + unit.toMillis(time);
        while (!isTerminated() && System.currentTimeMillis() < until) wait(Math.max(1, until - System.currentTimeMillis()));
        return isTerminated();
    }
    public <T> java.util.List<Future<T>> invokeAll(java.util.Collection<? extends Callable<T>> work) throws InterruptedException {
        java.util.ArrayList<Future<T>> out = new java.util.ArrayList<>();
        for (Callable<T> c : work) out.add(submit(c));
        for (Future<T> f : out) try { f.get(); } catch (ExecutionException e) {}
        return out;
    }
    public void close() {
        shutdown();
        try { awaitTermination(1L << 40, TimeUnit.MILLISECONDS); } catch (InterruptedException e) {}
    }
}
