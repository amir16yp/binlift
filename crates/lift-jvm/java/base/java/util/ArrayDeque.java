package java.util;
/** A ring in an array. */
public class ArrayDeque<E> extends AbstractCollection<E> implements Deque<E> {
    private Object[] ring = new Object[16];
    private int head, size;
    public ArrayDeque() {}
    public ArrayDeque(int capacity) {}
    public ArrayDeque(Collection<? extends E> c) { for (E e : c) addLast(e); }
    public int size() { return size; }
    private void grow() {
        if (size < ring.length) return;
        Object[] bigger = new Object[ring.length * 2];
        for (int i = 0; i < size; i++) bigger[i] = ring[(head + i) & (ring.length - 1)];
        ring = bigger;
        head = 0;
    }
    public void addFirst(E e) { if (e == null) throw new NullPointerException(); grow(); head = (head - 1) & (ring.length - 1); ring[head] = e; size++; }
    public void addLast(E e) { if (e == null) throw new NullPointerException(); grow(); ring[(head + size) & (ring.length - 1)] = e; size++; }
    public boolean add(E e) { addLast(e); return true; }
    @SuppressWarnings("unchecked") private E at(int i) { return (E) ring[(head + i) & (ring.length - 1)]; }
    public E peekFirst() { return size == 0 ? null : at(0); }
    public E peekLast() { return size == 0 ? null : at(size - 1); }
    public E pollFirst() { if (size == 0) return null; E e = at(0); ring[head] = null; head = (head + 1) & (ring.length - 1); size--; return e; }
    public E pollLast() { if (size == 0) return null; E e = at(size - 1); ring[(head + size - 1) & (ring.length - 1)] = null; size--; return e; }
    private void drop(int i) {
        for (; i < size - 1; i++) ring[(head + i) & (ring.length - 1)] = at(i + 1);
        ring[(head + --size) & (ring.length - 1)] = null;
    }
    public Iterator<E> iterator() {
        return new Iterator<E>() {
            int i;
            public boolean hasNext() { return i < size; }
            public E next() { if (i >= size) throw new NoSuchElementException(); return at(i++); }
            public void remove() { drop(--i); }
        };
    }
    public Iterator<E> descendingIterator() {
        return new Iterator<E>() {
            int i = size - 1;
            public boolean hasNext() { return i >= 0; }
            public E next() { if (i < 0) throw new NoSuchElementException(); return at(i--); }
        };
    }
}
