package java.util.concurrent;
public class LinkedBlockingQueue<E> extends java.util.AbstractCollection<E> implements BlockingQueue<E> {
    private final java.util.ArrayDeque<E> items = new java.util.ArrayDeque<>();
    private final int most;
    public LinkedBlockingQueue() { most = 0x7fffffff; }
    public LinkedBlockingQueue(int n) { most = n; }
    public synchronized int size() { return items.size(); }
    public synchronized boolean offer(E e) { if (items.size() >= most) return false; items.addLast(e); notifyAll(); return true; }
    public boolean add(E e) { if (!offer(e)) throw new IllegalStateException("Queue full"); return true; }
    public synchronized void put(E e) throws InterruptedException { while (items.size() >= most) wait(); offer(e); }
    public synchronized E take() throws InterruptedException { while (items.isEmpty()) wait(); E e = items.pollFirst(); notifyAll(); return e; }
    public synchronized E poll() { E e = items.pollFirst(); notifyAll(); return e; }
    public synchronized E poll(long time, TimeUnit unit) throws InterruptedException {
        long until = System.currentTimeMillis() + unit.toMillis(time);
        while (items.isEmpty() && System.currentTimeMillis() < until) wait(Math.max(1, until - System.currentTimeMillis()));
        return poll();
    }
    public synchronized E peek() { return items.peekFirst(); }
    public java.util.Iterator<E> iterator() { return items.iterator(); }
}
