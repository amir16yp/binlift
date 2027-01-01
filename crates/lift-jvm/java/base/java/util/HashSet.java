package java.util;
public class HashSet<E> extends AbstractSet<E> {
    private final HashMap<E, Boolean> map;
    public HashSet() { map = new HashMap<>(); }
    public HashSet(int n) { map = new HashMap<>(); }
    public HashSet(Collection<? extends E> c) { this(); for (E e : c) add(e); }
    HashSet(HashMap<E, Boolean> m) { map = m; }
    public boolean add(E e) { return map.put(e, Boolean.TRUE) == null; }
    public boolean contains(Object o) { return map.containsKey(o); }
    public boolean remove(Object o) { return map.remove(o) != null; }
    public int size() { return map.size(); }
    public void clear() { map.clear(); }
    public Iterator<E> iterator() { return map.keySet().iterator(); }
}
