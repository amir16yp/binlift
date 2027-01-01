package java.util;
public class ArrayList<E> extends AbstractList<E> implements RandomAccess {
    private Object[] data;
    private int size;
    private int changes;
    public ArrayList() { data = new Object[10]; }
    public ArrayList(int capacity) { data = new Object[Math.max(capacity, 1)]; }
    public ArrayList(Collection<? extends E> c) { this(c.size()); for (E e : c) add(e); }
    public int size() { return size; }
    private void check(int i) { if (i < 0 || i >= size) throw new IndexOutOfBoundsException("Index " + i + " out of bounds for length " + size); }
    @SuppressWarnings("unchecked") public E get(int i) { check(i); return (E) data[i]; }
    public E set(int i, E e) { E old = get(i); data[i] = e; return old; }
    public void add(int i, E e) {
        if (i < 0 || i > size) throw new IndexOutOfBoundsException("Index: " + i + ", Size: " + size);
        if (size == data.length) data = Arrays.copyOf(data, size * 2 + 1);
        System.arraycopy(data, i, data, i + 1, size - i);
        data[i] = e;
        size++;
        changes++;
    }
    public E remove(int i) {
        E old = get(i);
        System.arraycopy(data, i + 1, data, i, size - i - 1);
        data[--size] = null;
        changes++;
        return old;
    }
    public int indexOf(Object o) { for (int i = 0; i < size; i++) if (Objects.equals(o, data[i])) return i; return -1; }
    public void clear() { while (size > 0) data[--size] = null; changes++; }
    public void ensureCapacity(int n) {}
    public void trimToSize() {}
    public Iterator<E> iterator() {
        return new Iterator<E>() {
            int at, expected = changes;
            public boolean hasNext() { return at < size; }
            public E next() {
                if (changes != expected) throw new ConcurrentModificationException();
                if (at >= size) throw new NoSuchElementException();
                return get(at++);
            }
            public void remove() { ArrayList.this.remove(--at); expected = changes; }
        };
    }
}
