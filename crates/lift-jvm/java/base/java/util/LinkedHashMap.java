package java.util;
public class LinkedHashMap<K, V> extends HashMap<K, V> {
    public LinkedHashMap() { super(16, true); }
    public LinkedHashMap(int capacity) { super(capacity, true); }
    public LinkedHashMap(Map<? extends K, ? extends V> m) { super(16, true); putAll(m); }
    public LinkedHashMap(int capacity, float load, boolean accessOrder) { super(capacity, true); if (accessOrder) throw new UnsupportedOperationException("maps kept in the order of use are not supported"); }
}
