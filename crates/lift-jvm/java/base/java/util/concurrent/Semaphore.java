package java.util.concurrent;
public class Semaphore {
    private int permits;
    public Semaphore(int n) { permits = n; }
    public Semaphore(int n, boolean fair) { permits = n; }
    public synchronized void acquire() throws InterruptedException { while (permits <= 0) wait(); permits--; }
    public synchronized boolean tryAcquire() { if (permits <= 0) return false; permits--; return true; }
    public synchronized void release() { permits++; notifyAll(); }
    public int availablePermits() { return permits; }
}
