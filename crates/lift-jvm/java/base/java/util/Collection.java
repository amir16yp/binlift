package java.util;
import java.util.function.*;
import java.util.stream.*;
public interface Collection<E> extends Iterable<E> {
    int size();
    default boolean isEmpty() { return size() == 0; }
    boolean add(E e);
    default boolean contains(Object o) { for (E e : this) if (Objects.equals(o, e)) return true; return false; }
    default boolean remove(Object o) {
        for (Iterator<E> i = iterator(); i.hasNext();) if (Objects.equals(o, i.next())) { i.remove(); return true; }
        return false;
    }
    default void clear() { for (Iterator<E> i = iterator(); i.hasNext();) { i.next(); i.remove(); } }
    default boolean addAll(Collection<? extends E> c) { boolean any = false; for (E e : c) any |= add(e); return any; }
    default boolean containsAll(Collection<?> c) { for (Object o : c) if (!contains(o)) return false; return true; }
    default boolean removeIf(Predicate<? super E> p) {
        boolean any = false;
        for (Iterator<E> i = iterator(); i.hasNext();) if (p.test(i.next())) { i.remove(); any = true; }
        return any;
    }
    default boolean removeAll(Collection<?> c) { return removeIf(c::contains); }
    default boolean retainAll(Collection<?> c) { return removeIf(e -> !c.contains(e)); }
    default Object[] toArray() { Object[] a = new Object[size()]; int i = 0; for (E e : this) a[i++] = e; return a; }
    @SuppressWarnings("unchecked") default <T> T[] toArray(T[] a) {
        if (a.length < size()) a = (T[]) Arrays.copyOf((Object[]) a, size());
        int i = 0;
        for (E e : this) a[i++] = (T) e;
        if (i < a.length) a[i] = null;
        return a;
    }
    default Stream<E> stream() { return Stream.over(iterator()); }
    default Stream<E> parallelStream() { return stream(); }
}
