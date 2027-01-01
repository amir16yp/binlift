package java.util;
public interface Set<E> extends Collection<E> {
    static <E> Set<E> of() { return new HashSet<E>(); }
    static <E> Set<E> of(E a) { return of0(a); }
    static <E> Set<E> of(E a, E b) { return of0(a, b); }
    static <E> Set<E> of(E a, E b, E c) { return of0(a, b, c); }
    static <E> Set<E> of(E a, E b, E c, E d) { return of0(a, b, c, d); }
    @SafeVarargs static <E> Set<E> of(E... a) { return of0(a); }
    @SafeVarargs private static <E> Set<E> of0(E... a) { HashSet<E> s = new HashSet<>(); for (E x : a) s.add(x); return s; }
    static <E> Set<E> copyOf(Collection<? extends E> c) { return new HashSet<E>(c); }
}
