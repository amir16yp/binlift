package java.util;
public class PriorityQueue<E> extends AbstractCollection<E> implements Queue<E> {
    private final ArrayList<E> heap = new ArrayList<>();
    private final Comparator<? super E> order;
    public PriorityQueue() { order = null; }
    public PriorityQueue(int n) { order = null; }
    public PriorityQueue(Comparator<? super E> c) { order = c; }
    public PriorityQueue(int n, Comparator<? super E> c) { order = c; }
    public PriorityQueue(Collection<? extends E> c) { order = null; for (E e : c) offer(e); }
    @SuppressWarnings("unchecked") private int compare(E a, E b) { return order != null ? order.compare(a, b) : ((Comparable<E>) a).compareTo(b); }
    public int size() { return heap.size(); }
    public boolean add(E e) { return offer(e); }
    public boolean offer(E e) {
        if (e == null) throw new NullPointerException();
        heap.add(e);
        up(heap.size() - 1);
        return true;
    }
    private void up(int i) {
        E e = heap.get(i);
        while (i > 0 && compare(e, heap.get((i - 1) / 2)) < 0) { heap.set(i, heap.get((i - 1) / 2)); i = (i - 1) / 2; }
        heap.set(i, e);
    }
    private void down(int i) {
        E e = heap.get(i);
        for (int c = i * 2 + 1; c < heap.size(); c = i * 2 + 1) {
            if (c + 1 < heap.size() && compare(heap.get(c + 1), heap.get(c)) < 0) c++;
            if (compare(e, heap.get(c)) <= 0) break;
            heap.set(i, heap.get(c));
            i = c;
        }
        heap.set(i, e);
    }
    private E removeAt(int i) {
        E out = heap.get(i), last = heap.remove(heap.size() - 1);
        if (i < heap.size()) { heap.set(i, last); down(i); up(i); }
        return out;
    }
    public E peek() { return heap.isEmpty() ? null : heap.get(0); }
    public E poll() { return heap.isEmpty() ? null : removeAt(0); }
    public boolean remove(Object o) { int i = heap.indexOf(o); if (i < 0) return false; removeAt(i); return true; }
    public void clear() { heap.clear(); }
    public Iterator<E> iterator() {
        return new Iterator<E>() {
            int i;
            public boolean hasNext() { return i < heap.size(); }
            public E next() { return heap.get(i++); }
            public void remove() { removeAt(--i); }
        };
    }
}
