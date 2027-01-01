package java.util;
import java.util.function.*;
public interface List<E> extends Collection<E> {
    E get(int i);
    E set(int i, E e);
    void add(int i, E e);
    E remove(int i);
    default int indexOf(Object o) { for (int i = 0; i < size(); i++) if (Objects.equals(o, get(i))) return i; return -1; }
    default int lastIndexOf(Object o) { for (int i = size() - 1; i >= 0; i--) if (Objects.equals(o, get(i))) return i; return -1; }
    default List<E> subList(int from, int to) { ArrayList<E> l = new ArrayList<>(); for (int i = from; i < to; i++) l.add(get(i)); return l; }
    @SuppressWarnings("unchecked") default void sort(Comparator<? super E> c) {
        Object[] a = toArray();
        Arrays.sort(a, (Comparator<Object>) c);
        for (int i = 0; i < a.length; i++) set(i, (E) a[i]);
    }
    default void replaceAll(UnaryOperator<E> f) { for (int i = 0; i < size(); i++) set(i, f.apply(get(i))); }
    default boolean addAll(int at, Collection<? extends E> c) { for (E e : c) add(at++, e); return !c.isEmpty(); }
    default ListIterator<E> listIterator() { return listIterator(0); }
    default ListIterator<E> listIterator(int from) { return new Listing<E>(this, from); }
    default E getFirst() { if (isEmpty()) throw new NoSuchElementException(); return get(0); }
    default E getLast() { if (isEmpty()) throw new NoSuchElementException(); return get(size() - 1); }
    default E removeFirst() { if (isEmpty()) throw new NoSuchElementException(); return remove(0); }
    default E removeLast() { if (isEmpty()) throw new NoSuchElementException(); return remove(size() - 1); }
    default List<E> reversed() { ArrayList<E> l = new ArrayList<>(this); Collections.reverse(l); return l; }
    static <E> List<E> of() { return new ArrayList<E>(); }
    static <E> List<E> of(E a) { return of0(a); }
    static <E> List<E> of(E a, E b) { return of0(a, b); }
    static <E> List<E> of(E a, E b, E c) { return of0(a, b, c); }
    static <E> List<E> of(E a, E b, E c, E d) { return of0(a, b, c, d); }
    static <E> List<E> of(E a, E b, E c, E d, E e) { return of0(a, b, c, d, e); }
    @SafeVarargs static <E> List<E> of(E... a) { return of0(a); }
    @SafeVarargs private static <E> List<E> of0(E... a) { ArrayList<E> l = new ArrayList<>(); for (E x : a) l.add(x); return l; }
    static <E> List<E> copyOf(Collection<? extends E> c) { return new ArrayList<E>(c); }
}
