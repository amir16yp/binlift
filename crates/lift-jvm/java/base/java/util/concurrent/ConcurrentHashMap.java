package java.util.concurrent;
public class ConcurrentHashMap<K, V> extends java.util.HashMap<K, V> implements ConcurrentMap<K, V> {
    public ConcurrentHashMap() {}
    public ConcurrentHashMap(int n) { super(n); }
    public synchronized V put(K k, V v) { return super.put(k, v); }
    public synchronized V remove(Object k) { return super.remove(k); }
    public synchronized V putIfAbsent(K k, V v) { return super.putIfAbsent(k, v); }
    public synchronized V computeIfAbsent(K k, java.util.function.Function<? super K, ? extends V> f) { return super.computeIfAbsent(k, f); }
    public synchronized V compute(K k, java.util.function.BiFunction<? super K, ? super V, ? extends V> f) { return super.compute(k, f); }
    public synchronized V merge(K k, V v, java.util.function.BiFunction<? super V, ? super V, ? extends V> f) { return super.merge(k, v, f); }
}
