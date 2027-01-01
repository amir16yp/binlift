package java.util;
public abstract class AbstractList<E> extends AbstractCollection<E> implements List<E> {
    public E set(int i, E e) { throw new UnsupportedOperationException(); }
    public void add(int i, E e) { throw new UnsupportedOperationException(); }
    public E remove(int i) { throw new UnsupportedOperationException(); }
    public boolean add(E e) { add(size(), e); return true; }
    public boolean remove(Object o) { int i = indexOf(o); if (i < 0) return false; remove(i); return true; }
    public boolean contains(Object o) { return indexOf(o) >= 0; }
    public Iterator<E> iterator() { return listIterator(0); }
    public boolean equals(Object o) {
        if (!(o instanceof List)) return false;
        List<?> l = (List<?>) o;
        if (l.size() != size()) return false;
        for (int i = 0; i < size(); i++) if (!Objects.equals(get(i), l.get(i))) return false;
        return true;
    }
    public int hashCode() { int h = 1; for (E e : this) h = 31 * h + Objects.hashCode(e); return h; }
}
