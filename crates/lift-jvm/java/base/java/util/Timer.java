package java.util;
public class Timer {
    private final java.util.concurrent.ScheduledExecutorService pool = java.util.concurrent.Executors.newSingleThreadScheduledExecutor();
    public Timer() {}
    public Timer(boolean daemon) {}
    public Timer(String name) {}
    private void add(TimerTask t, long delay, long period, boolean fixedRate) {
        java.util.concurrent.TimeUnit ms = java.util.concurrent.TimeUnit.MILLISECONDS;
        if (period == 0) t.scheduled = pool.schedule(t, delay, ms);
        else if (fixedRate) t.scheduled = pool.scheduleAtFixedRate(t, delay, period, ms);
        else t.scheduled = pool.scheduleWithFixedDelay(t, delay, period, ms);
    }
    public void schedule(TimerTask t, long delay) { add(t, delay, 0, false); }
    public void schedule(TimerTask t, long delay, long period) { add(t, delay, period, false); }
    public void scheduleAtFixedRate(TimerTask t, long delay, long period) { add(t, delay, period, true); }
    public void cancel() { pool.shutdownNow(); }
}
