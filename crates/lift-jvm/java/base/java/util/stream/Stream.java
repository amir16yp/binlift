package java.util.stream;
import java.util.*;
import java.util.function.*;
public interface Stream<T> {
    Iterator<T> iterator();
    static <T> Stream<T> over(Iterator<T> i) { return () -> i; }
    static <T> Stream<T> of(T a) { return Arrays.stream(one(a)); }
    @SafeVarargs static <T> Stream<T> of(T... a) { return Arrays.stream(a); }
    @SafeVarargs private static <T> T[] one(T... a) { return a; }
    static <T> Stream<T> empty() { return new ArrayList<T>().stream(); }
    static <T> Stream<T> generate(Supplier<? extends T> f) {
        return over(new Iterator<T>() { public boolean hasNext() { return true; } public T next() { return f.get(); } });
    }
    static <T> Stream<T> iterate(T seed, UnaryOperator<T> f) {
        return over(new Iterator<T>() {
            T at; boolean begun;
            public boolean hasNext() { return true; }
            public T next() { at = begun ? f.apply(at) : seed; begun = true; return at; }
        });
    }
    static <T> Stream<T> concat(Stream<? extends T> a, Stream<? extends T> b) {
        ArrayList<T> l = new ArrayList<>();
        a.forEach(l::add);
        b.forEach(l::add);
        return l.stream();
    }
    default <R> Stream<R> map(Function<? super T, ? extends R> f) {
        Iterator<T> i = iterator();
        return over(new Iterator<R>() { public boolean hasNext() { return i.hasNext(); } public R next() { return f.apply(i.next()); } });
    }
    default Stream<T> filter(Predicate<? super T> p) {
        Iterator<T> i = iterator();
        return over(new Iterator<T>() {
            T held; boolean have;
            public boolean hasNext() {
                while (!have && i.hasNext()) { held = i.next(); have = p.test(held); }
                return have;
            }
            public T next() { if (!hasNext()) throw new NoSuchElementException(); have = false; return held; }
        });
    }
    default <R> Stream<R> flatMap(Function<? super T, ? extends Stream<? extends R>> f) {
        Iterator<T> outer = iterator();
        return over(new Iterator<R>() {
            Iterator<? extends R> inner;
            public boolean hasNext() {
                while ((inner == null || !inner.hasNext()) && outer.hasNext()) inner = f.apply(outer.next()).iterator();
                return inner != null && inner.hasNext();
            }
            public R next() { if (!hasNext()) throw new NoSuchElementException(); return inner.next(); }
        });
    }
    default Stream<T> peek(Consumer<? super T> f) { return map(t -> { f.accept(t); return t; }); }
    default Stream<T> limit(long n) {
        Iterator<T> i = iterator();
        return over(new Iterator<T>() { long left = n; public boolean hasNext() { return left > 0 && i.hasNext(); } public T next() { left--; return i.next(); } });
    }
    default Stream<T> skip(long n) { Iterator<T> i = iterator(); for (long k = 0; k < n && i.hasNext(); k++) i.next(); return over(i); }
    default Stream<T> takeWhile(Predicate<? super T> p) { ArrayList<T> l = new ArrayList<>(); for (Iterator<T> i = iterator(); i.hasNext();) { T t = i.next(); if (!p.test(t)) break; l.add(t); } return l.stream(); }
    default Stream<T> sorted() { ArrayList<T> l = toMutable(); Object[] a = l.toArray(); Arrays.sort(a); ArrayList<T> out = new ArrayList<>(); for (Object o : a) { @SuppressWarnings("unchecked") T t = (T) o; out.add(t); } return out.stream(); }
    default Stream<T> sorted(Comparator<? super T> c) { ArrayList<T> l = toMutable(); l.sort(c); return l.stream(); }
    default Stream<T> distinct() { LinkedHashSet<T> s = new LinkedHashSet<>(); forEach(s::add); return s.stream(); }
    default Stream<T> parallel() { return this; }
    default Stream<T> sequential() { return this; }
    private ArrayList<T> toMutable() { ArrayList<T> l = new ArrayList<>(); forEach(l::add); return l; }
    default void forEach(Consumer<? super T> f) { for (Iterator<T> i = iterator(); i.hasNext();) f.accept(i.next()); }
    default void forEachOrdered(Consumer<? super T> f) { forEach(f); }
    default List<T> toList() { return toMutable(); }
    default Object[] toArray() { return toMutable().toArray(); }
    default <A> A[] toArray(IntFunction<A[]> f) { ArrayList<T> l = toMutable(); return l.toArray(f.apply(l.size())); }
    default long count() { long n = 0; for (Iterator<T> i = iterator(); i.hasNext(); i.next()) n++; return n; }
    default T reduce(T from, BinaryOperator<T> f) { for (Iterator<T> i = iterator(); i.hasNext();) from = f.apply(from, i.next()); return from; }
    default Optional<T> reduce(BinaryOperator<T> f) { Iterator<T> i = iterator(); if (!i.hasNext()) return Optional.<T>empty(); T at = i.next(); while (i.hasNext()) at = f.apply(at, i.next()); return Optional.of(at); }
    default Optional<T> findFirst() { Iterator<T> i = iterator(); return i.hasNext() ? Optional.of(i.next()) : Optional.<T>empty(); }
    default Optional<T> findAny() { return findFirst(); }
    default boolean anyMatch(Predicate<? super T> p) { for (Iterator<T> i = iterator(); i.hasNext();) if (p.test(i.next())) return true; return false; }
    default boolean noneMatch(Predicate<? super T> p) { return !anyMatch(p); }
    default boolean allMatch(Predicate<? super T> p) { return !anyMatch(t -> !p.test(t)); }
    default Optional<T> max(Comparator<? super T> c) { return reduce((a, b) -> c.compare(a, b) >= 0 ? a : b); }
    default Optional<T> min(Comparator<? super T> c) { return reduce((a, b) -> c.compare(a, b) <= 0 ? a : b); }
    default <R, A> R collect(Collector<? super T, A, R> c) {
        A into = c.supplier().get();
        for (Iterator<T> i = iterator(); i.hasNext();) c.accumulator().accept(into, i.next());
        return c.finisher().apply(into);
    }
    default IntStream mapToInt(ToIntFunction<? super T> f) {
        Iterator<T> i = iterator();
        return IntStream.over(new IntStream.Source() { public boolean hasNext() { return i.hasNext(); } public int next() { return f.applyAsInt(i.next()); } });
    }
    default DoubleStream mapToDouble(ToDoubleFunction<? super T> f) {
        Iterator<T> i = iterator();
        return DoubleStream.over(new DoubleStream.Source() { public boolean hasNext() { return i.hasNext(); } public double next() { return f.applyAsDouble(i.next()); } });
    }
    default LongStream mapToLong(ToLongFunction<? super T> f) {
        Iterator<T> i = iterator();
        return LongStream.over(new LongStream.Source() { public boolean hasNext() { return i.hasNext(); } public long next() { return f.applyAsLong(i.next()); } });
    }
}
