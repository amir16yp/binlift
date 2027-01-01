package java.util;
import java.util.function.*;
public interface Map<K, V> {
    interface Entry<K, V> {
        K getKey();
        V getValue();
        V setValue(V v);
    }
    V get(Object k);
    V put(K k, V v);
    V remove(Object k);
    boolean containsKey(Object k);
    int size();
    void clear();
    Set<Map.Entry<K, V>> entrySet();
    default boolean isEmpty() { return size() == 0; }
    default Set<K> keySet() {
        Map<K, V> map = this;
        return new AbstractSet<K>() {
            public int size() { return map.size(); }
            public boolean contains(Object k) { return map.containsKey(k); }
            public Iterator<K> iterator() {
                Iterator<Map.Entry<K, V>> i = map.entrySet().iterator();
                return new Iterator<K>() {
                    public boolean hasNext() { return i.hasNext(); }
                    public K next() { return i.next().getKey(); }
                    public void remove() { i.remove(); }
                };
            }
        };
    }
    default Collection<V> values() {
        Map<K, V> map = this;
        return new AbstractCollection<V>() {
            public int size() { return map.size(); }
            public Iterator<V> iterator() {
                Iterator<Map.Entry<K, V>> i = map.entrySet().iterator();
                return new Iterator<V>() {
                    public boolean hasNext() { return i.hasNext(); }
                    public V next() { return i.next().getValue(); }
                    public void remove() { i.remove(); }
                };
            }
        };
    }
    default boolean containsValue(Object v) { for (V x : values()) if (Objects.equals(v, x)) return true; return false; }
    default V getOrDefault(Object k, V v) { return containsKey(k) ? get(k) : v; }
    default V putIfAbsent(K k, V v) { V old = get(k); if (old == null) put(k, v); return old; }
    default void putAll(Map<? extends K, ? extends V> m) { for (Map.Entry<? extends K, ? extends V> e : m.entrySet()) put(e.getKey(), e.getValue()); }
    default void forEach(BiConsumer<? super K, ? super V> f) { for (Map.Entry<K, V> e : entrySet()) f.accept(e.getKey(), e.getValue()); }
    default V computeIfAbsent(K k, Function<? super K, ? extends V> f) {
        V v = get(k);
        if (v == null) { v = f.apply(k); if (v != null) put(k, v); }
        return v;
    }
    default V computeIfPresent(K k, BiFunction<? super K, ? super V, ? extends V> f) { return get(k) == null ? null : compute(k, f); }
    default V compute(K k, BiFunction<? super K, ? super V, ? extends V> f) {
        V v = f.apply(k, get(k));
        if (v == null) remove(k); else put(k, v);
        return v;
    }
    default V merge(K k, V v, BiFunction<? super V, ? super V, ? extends V> f) {
        V old = get(k), now = old == null ? v : f.apply(old, v);
        if (now == null) remove(k); else put(k, now);
        return now;
    }
    static <K, V> Map<K, V> of() { return new HashMap<K, V>(); }
    static <K, V> Map<K, V> of(K a, V b) { HashMap<K, V> m = new HashMap<>(); m.put(a, b); return m; }
    static <K, V> Map<K, V> of(K a, V b, K c, V d) { Map<K, V> m = of(a, b); m.put(c, d); return m; }
    static <K, V> Map<K, V> of(K a, V b, K c, V d, K e, V f) { Map<K, V> m = of(a, b, c, d); m.put(e, f); return m; }
    static <K, V> Map<K, V> of(K a, V b, K c, V d, K e, V f, K g, V h) { Map<K, V> m = of(a, b, c, d, e, f); m.put(g, h); return m; }
}
