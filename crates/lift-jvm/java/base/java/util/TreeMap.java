package java.util;
/** Keys kept sorted in a list. */
public class TreeMap<K, V> extends AbstractMap<K, V> implements SortedMap<K, V> {
    private final ArrayList<Map.Entry<K, V>> entries = new ArrayList<>();
    private final Comparator<? super K> order;
    public TreeMap() { order = null; }
    public TreeMap(Comparator<? super K> c) { order = c; }
    public TreeMap(Map<? extends K, ? extends V> m) { order = null; putAll(m); }
    /** Where the key is, or -(where it belongs) - 1. */
    Comparator<? super K> order() { return order; }
    @SuppressWarnings("unchecked") private int find(Object k) {
        int lo = 0, hi = entries.size() - 1;
        while (lo <= hi) {
            int mid = (lo + hi) >>> 1;
            K other = entries.get(mid).getKey();
            int c = order != null ? order.compare(other, (K) k) : ((Comparable<Object>) other).compareTo(k);
            if (c < 0) lo = mid + 1; else if (c > 0) hi = mid - 1; else return mid;
        }
        return -lo - 1;
    }
    public V get(Object k) { int i = find(k); return i < 0 ? null : entries.get(i).getValue(); }
    public boolean containsKey(Object k) { return find(k) >= 0; }
    public V put(K k, V v) {
        int i = find(k);
        if (i >= 0) return entries.get(i).setValue(v);
        entries.add(-i - 1, new AbstractMap.SimpleEntry<K, V>(k, v));
        return null;
    }
    public V remove(Object k) { int i = find(k); return i < 0 ? null : entries.remove(i).getValue(); }
    public int size() { return entries.size(); }
    public void clear() { entries.clear(); }
    public Set<Map.Entry<K, V>> entrySet() {
        return new AbstractSet<Map.Entry<K, V>>() {
            public int size() { return entries.size(); }
            public Iterator<Map.Entry<K, V>> iterator() { return entries.iterator(); }
        };
    }
    private K key(int i) { return i < 0 || i >= entries.size() ? null : entries.get(i).getKey(); }
    public K firstKey() { if (entries.isEmpty()) throw new NoSuchElementException(); return key(0); }
    public K lastKey() { if (entries.isEmpty()) throw new NoSuchElementException(); return key(size() - 1); }
    public Map.Entry<K, V> firstEntry() { return entries.isEmpty() ? null : entries.get(0); }
    public Map.Entry<K, V> lastEntry() { return entries.isEmpty() ? null : entries.get(size() - 1); }
    public K floorKey(K k) { int i = find(k); return key(i >= 0 ? i : -i - 2); }
    public K ceilingKey(K k) { int i = find(k); return key(i >= 0 ? i : -i - 1); }
    public K lowerKey(K k) { int i = find(k); return key(i >= 0 ? i - 1 : -i - 2); }
    public K higherKey(K k) { int i = find(k); return key(i >= 0 ? i + 1 : -i - 1); }
}
