package java.util;
public abstract class AbstractMap<K, V> implements Map<K, V> {
    public static class SimpleEntry<K, V> implements Map.Entry<K, V> {
        private final K key;
        private V value;
        public SimpleEntry(K k, V v) { key = k; value = v; }
        public K getKey() { return key; }
        public V getValue() { return value; }
        public V setValue(V v) { V old = value; value = v; return old; }
        public boolean equals(Object o) { return o instanceof Map.Entry && Objects.equals(key, ((Map.Entry<?, ?>) o).getKey()) && Objects.equals(value, ((Map.Entry<?, ?>) o).getValue()); }
        public int hashCode() { return Objects.hashCode(key) ^ Objects.hashCode(value); }
        public String toString() { return key + "=" + value; }
    }
    public String toString() {
        StringBuilder b = new StringBuilder("{");
        for (Map.Entry<K, V> e : entrySet()) { if (b.length() > 1) b.append(", "); b.append(e.getKey()).append('=').append(e.getValue()); }
        return b.append('}').toString();
    }
    public boolean equals(Object o) {
        if (!(o instanceof Map) || ((Map<?, ?>) o).size() != size()) return false;
        for (Map.Entry<K, V> e : entrySet()) if (!Objects.equals(e.getValue(), ((Map<?, ?>) o).get(e.getKey()))) return false;
        return true;
    }
    public int hashCode() { int h = 0; for (Map.Entry<K, V> e : entrySet()) h += e.hashCode(); return h; }
}
