package java.util;
public class TreeSet<E> extends AbstractSet<E> implements SortedSet<E> {
    private final TreeMap<E, Boolean> map;
    @SuppressWarnings("unchecked") public TreeSet(SortedSet<E> s) { this(s instanceof TreeSet ? (Comparator<E>) ((TreeSet<E>) s).order() : null); addAll(s); }
    private Comparator<? super E> order() { return map.order(); }
    public TreeSet() { map = new TreeMap<>(); }
    public TreeSet(Comparator<? super E> c) { map = new TreeMap<>(c); }
    public TreeSet(Collection<? extends E> c) { this(); for (E e : c) add(e); }
    public boolean add(E e) { return map.put(e, Boolean.TRUE) == null; }
    public boolean contains(Object o) { return map.containsKey(o); }
    public boolean remove(Object o) { return map.remove(o) != null; }
    public int size() { return map.size(); }
    public void clear() { map.clear(); }
    public Iterator<E> iterator() { return map.keySet().iterator(); }
    public E first() { return map.firstKey(); }
    public E last() { return map.lastKey(); }
    public E floor(E e) { return map.floorKey(e); }
    public E ceiling(E e) { return map.ceilingKey(e); }
    public E lower(E e) { return map.lowerKey(e); }
    public E higher(E e) { return map.higherKey(e); }
    public E pollFirst() { if (isEmpty()) return null; E e = first(); remove(e); return e; }
    public E pollLast() { if (isEmpty()) return null; E e = last(); remove(e); return e; }
}
