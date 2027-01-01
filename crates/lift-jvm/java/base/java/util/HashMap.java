package java.util;
/** Buckets as the JDK's are, so that programs go through their keys in the same order. */
public class HashMap<K, V> extends AbstractMap<K, V> {
    static class Node<K, V> extends AbstractMap.SimpleEntry<K, V> {
        final int hash;
        Node<K, V> next, before, after;
        Node(int h, K k, V v) { super(k, v); hash = h; }
    }
    private Node<K, V>[] table;
    private int size;
    /* The order of insertion, which LinkedHashMap goes by. */
    Node<K, V> first, last;
    final boolean linked;
    public HashMap() { this(16, false); }
    public HashMap(int capacity) { this(capacity, false); }
    public HashMap(int capacity, float load) { this(capacity, false); }
    public HashMap(Map<? extends K, ? extends V> m) { this(16, false); putAll(m); }
    @SuppressWarnings("unchecked") HashMap(int capacity, boolean linked) {
        int n = 1;
        while (n < capacity) n *= 2;
        table = (Node<K, V>[]) new Node<?, ?>[n];
        this.linked = linked;
    }
    private static int hash(Object k) { int h = k == null ? 0 : k.hashCode(); return h ^ (h >>> 16); }
    private Node<K, V> find(Object k) {
        int h = hash(k);
        for (Node<K, V> n = table[h & (table.length - 1)]; n != null; n = n.next)
            if (n.hash == h && Objects.equals(k, n.getKey())) return n;
        return null;
    }
    public V get(Object k) { Node<K, V> n = find(k); return n == null ? null : n.getValue(); }
    public boolean containsKey(Object k) { return find(k) != null; }
    public V put(K k, V v) {
        Node<K, V> n = find(k);
        if (n != null) return n.setValue(v);
        n = new Node<>(hash(k), k, v);
        append(table, n);
        if (last == null) first = n; else { last.after = n; n.before = last; }
        last = n;
        if (++size > table.length - table.length / 4) grow();
        return null;
    }
    /* The JDK's compute, computeIfAbsent and merge put a new key at the head of
     * its bucket, and make room before rather than after. */
    private void add(K k, V v) {
        if (size > table.length - table.length / 4) grow();
        Node<K, V> n = new Node<>(hash(k), k, v);
        int b = n.hash & (table.length - 1);
        n.next = table[b];
        table[b] = n;
        if (last == null) first = n; else { last.after = n; n.before = last; }
        last = n;
        size++;
    }
    public V computeIfAbsent(K k, java.util.function.Function<? super K, ? extends V> f) {
        Node<K, V> n = find(k);
        if (n != null && n.getValue() != null) return n.getValue();
        V v = f.apply(k);
        if (v == null) return null;
        n = find(k);
        if (n != null) n.setValue(v); else add(k, v);
        return v;
    }
    public V compute(K k, java.util.function.BiFunction<? super K, ? super V, ? extends V> f) {
        Node<K, V> n = find(k);
        V v = f.apply(k, n == null ? null : n.getValue());
        n = find(k);
        if (v == null) { if (n != null) remove(k); }
        else if (n != null) n.setValue(v);
        else add(k, v);
        return v;
    }
    public V merge(K k, V v, java.util.function.BiFunction<? super V, ? super V, ? extends V> f) {
        Node<K, V> n = find(k);
        V now = n == null || n.getValue() == null ? v : f.apply(n.getValue(), v);
        n = find(k);
        if (now == null) { if (n != null) remove(k); }
        else if (n != null) n.setValue(now);
        else add(k, now);
        return now;
    }
    private static <K, V> void append(Node<K, V>[] t, Node<K, V> n) {
        int b = n.hash & (t.length - 1);
        n.next = null;
        if (t[b] == null) { t[b] = n; return; }
        Node<K, V> at = t[b];
        while (at.next != null) at = at.next;
        at.next = n;
    }
    @SuppressWarnings("unchecked") private void grow() {
        Node<K, V>[] old = table, bigger = (Node<K, V>[]) new Node<?, ?>[old.length * 2];
        for (Node<K, V> n : old)
            while (n != null) { Node<K, V> next = n.next; append(bigger, n); n = next; }
        table = bigger;
    }
    public V remove(Object k) {
        int h = hash(k), b = h & (table.length - 1);
        Node<K, V> before = null;
        for (Node<K, V> n = table[b]; n != null; before = n, n = n.next)
            if (n.hash == h && Objects.equals(k, n.getKey())) {
                if (before == null) table[b] = n.next; else before.next = n.next;
                if (n.before == null) first = n.after; else n.before.after = n.after;
                if (n.after == null) last = n.before; else n.after.before = n.before;
                size--;
                return n.getValue();
            }
        return null;
    }
    public int size() { return size; }
    @SuppressWarnings("unchecked") public void clear() { table = (Node<K, V>[]) new Node<?, ?>[16]; size = 0; first = last = null; }
    public Set<Map.Entry<K, V>> entrySet() {
        return new AbstractSet<Map.Entry<K, V>>() {
            public int size() { return size; }
            public Iterator<Map.Entry<K, V>> iterator() {
                return new Iterator<Map.Entry<K, V>>() {
                    Node<K, V> next, now;
                    int bucket;
                    { if (linked) next = first; else seek(); }
                    private void seek() { while (next == null && bucket < table.length) next = table[bucket++]; }
                    public boolean hasNext() { return next != null; }
                    public Map.Entry<K, V> next() {
                        if (next == null) throw new NoSuchElementException();
                        now = next;
                        if (linked) next = now.after; else { next = now.next; seek(); }
                        return now;
                    }
                    public void remove() { HashMap.this.remove(now.getKey()); }
                };
            }
        };
    }
}
