package java.util;
public final class Collections {
    public static <T extends Comparable<? super T>> void sort(List<T> l) { l.sort(Comparator.naturalOrder()); }
    public static <T> void sort(List<T> l, Comparator<? super T> c) { l.sort(c); }
    public static <T> Comparator<T> reverseOrder() { return (a, b) -> { @SuppressWarnings("unchecked") Comparable<T> c = (Comparable<T>) b; return c.compareTo(a); }; }
    public static <T> Comparator<T> reverseOrder(Comparator<T> c) { return c.reversed(); }
    public static void reverse(List<?> l) { for (int a = 0, b = l.size() - 1; a < b; a++, b--) swap(l, a, b); }
    @SuppressWarnings("unchecked") public static void swap(List<?> l, int a, int b) { List<Object> o = (List<Object>) l; o.set(a, o.set(b, o.get(a))); }
    public static void shuffle(List<?> l) { shuffle(l, new Random()); }
    public static void shuffle(List<?> l, Random r) { for (int i = l.size(); i > 1; i--) swap(l, i - 1, r.nextInt(i)); }
    public static <T extends Comparable<? super T>> T max(Collection<? extends T> c) { return max(c, Comparator.naturalOrder()); }
    public static <T extends Comparable<? super T>> T min(Collection<? extends T> c) { return min(c, Comparator.naturalOrder()); }
    public static <T> T max(Collection<? extends T> c, Comparator<? super T> by) { T best = null; boolean any = false; for (T t : c) if (!any || by.compare(t, best) > 0) { best = t; any = true; } if (!any) throw new NoSuchElementException(); return best; }
    public static <T> T min(Collection<? extends T> c, Comparator<? super T> by) { return max(c, by.reversed()); }
    public static <T> List<T> unmodifiableList(List<? extends T> l) { return new ArrayList<T>(l); }
    public static <T> Set<T> unmodifiableSet(Set<? extends T> s) { return new LinkedHashSet<T>(s); }
    public static <K, V> Map<K, V> unmodifiableMap(Map<K, V> m) { return m; }
    public static <T> Collection<T> unmodifiableCollection(Collection<T> c) { return c; }
    public static <T> List<T> synchronizedList(List<T> l) { return l; }
    public static <K, V> Map<K, V> synchronizedMap(Map<K, V> m) { return m; }
    public static <T> List<T> emptyList() { return new ArrayList<T>(); }
    public static <T> Set<T> emptySet() { return new HashSet<T>(); }
    public static <K, V> Map<K, V> emptyMap() { return new HashMap<K, V>(); }
    public static <T> List<T> singletonList(T t) { return List.of(t); }
    public static <T> Set<T> singleton(T t) { return Set.of(t); }
    public static <T> List<T> nCopies(int n, T t) { ArrayList<T> l = new ArrayList<>(); for (int i = 0; i < n; i++) l.add(t); return l; }
    public static <T> boolean addAll(Collection<? super T> c, T... more) { boolean any = false; for (T t : more) any |= c.add(t); return any; }
    public static int frequency(Collection<?> c, Object o) { int n = 0; for (Object x : c) if (Objects.equals(o, x)) n++; return n; }
    /* Threads here only change places where they block. */
    public static <T> Set<T> synchronizedSet(Set<T> s) { return s; }
    public static <T> Enumeration<T> enumeration(Collection<T> c) {
        Iterator<T> i = c.iterator();
        return new Enumeration<T>() {
            public boolean hasMoreElements() { return i.hasNext(); }
            public T nextElement() { return i.next(); }
        };
    }
}
