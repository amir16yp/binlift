package java.util.concurrent;
public class CountDownLatch {
    private long count;
    public CountDownLatch(int n) { count = n; }
    public synchronized void countDown() { if (count > 0 && --count == 0) notifyAll(); }
    public long getCount() { return count; }
    public synchronized void await() throws InterruptedException { while (count > 0) wait(); }
    public synchronized boolean await(long time, TimeUnit unit) throws InterruptedException {
        long until = System.currentTimeMillis() + unit.toMillis(time);
        while (count > 0 && System.currentTimeMillis() < until) wait(Math.max(1, until - System.currentTimeMillis()));
        return count == 0;
    }
}
