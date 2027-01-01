package java.util;
public abstract class TimerTask implements Runnable {
    java.util.concurrent.ScheduledFuture<?> scheduled;
    public boolean cancel() { return scheduled != null && scheduled.cancel(false); }
}
