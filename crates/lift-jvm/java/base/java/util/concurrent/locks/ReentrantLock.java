package java.util.concurrent.locks;
public class ReentrantLock implements Lock {
    private Thread owner;
    private int count;
    public ReentrantLock() {}
    public ReentrantLock(boolean fair) {}
    public void lock() {
        Thread me = Thread.currentThread();
        while (owner != null && owner != me) Thread.yield();
        owner = me;
        count++;
    }
    public void lockInterruptibly() throws InterruptedException { lock(); }
    public boolean tryLock() { if (owner != null && owner != Thread.currentThread()) return false; lock(); return true; }
    public void unlock() {
        if (owner != Thread.currentThread()) throw new IllegalMonitorStateException();
        if (--count == 0) owner = null;
    }
    public boolean isHeldByCurrentThread() { return owner == Thread.currentThread(); }
    public Condition newCondition() {
        return new Condition() {
            private int signals, waiting;
            public void await() throws InterruptedException {
                int held = count;
                count = 0;
                owner = null;
                waiting++;
                while (signals == 0) Thread.sleep(1);
                signals--;
                waiting--;
                lock();
                count = held;
            }
            public void signal() { if (signals < waiting) signals++; }
            public void signalAll() { signals = waiting; }
        };
    }
}
