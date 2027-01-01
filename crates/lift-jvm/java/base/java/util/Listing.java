package java.util;
final class Listing<E> implements ListIterator<E> {
    private final List<E> list;
    private int at, last = -1;
    Listing(List<E> l, int from) { list = l; at = from; }
    public boolean hasNext() { return at < list.size(); }
    public E next() { if (!hasNext()) throw new NoSuchElementException(); last = at; return list.get(at++); }
    public boolean hasPrevious() { return at > 0; }
    public E previous() { if (at <= 0) throw new NoSuchElementException(); last = --at; return list.get(at); }
    public int nextIndex() { return at; }
    public int previousIndex() { return at - 1; }
    public void remove() { list.remove(last); if (last < at) at--; last = -1; }
    public void set(E e) { list.set(last, e); }
    public void add(E e) { list.add(at++, e); last = -1; }
}
