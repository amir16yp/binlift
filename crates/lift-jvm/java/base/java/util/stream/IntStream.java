package java.util.stream;
import java.util.*;
import java.util.function.*;
public interface IntStream {
    interface Source { boolean hasNext(); int next(); }
    Source source();
    static IntStream over(Source s) { return () -> s; }
    static IntStream of(int... a) { return over(new Source() { int i; public boolean hasNext() { return i < a.length; } public int next() { return a[i++]; } }); }
    default IntStream map(IntUnaryOperator f) { Source s = source(); return over(new Source() { public boolean hasNext() { return s.hasNext(); } public int next() { return f.applyAsInt(s.next()); } }); }
    default IntStream filter(IntPredicate p) {
        Source s = source();
        return over(new Source() {
            int held; boolean have;
            public boolean hasNext() { while (!have && s.hasNext()) { held = s.next(); have = p.test(held); } return have; }
            public int next() { hasNext(); have = false; return held; }
        });
    }
    default IntStream limit(long n) { Source s = source(); return over(new Source() { long left = n; public boolean hasNext() { return left > 0 && s.hasNext(); } public int next() { left--; return s.next(); } }); }
    default IntStream skip(long n) { Source s = source(); for (long k = 0; k < n && s.hasNext(); k++) s.next(); return over(s); }
    default int[] toArray() {
        int[] a = new int[16];
        int n = 0;
        for (Source s = source(); s.hasNext();) { if (n == a.length) a = Arrays.copyOf(a, n * 2); a[n++] = s.next(); }
        return Arrays.copyOf(a, n);
    }
    default IntStream sorted() { int[] a = toArray(); Arrays.sort(a); return of(a); }
    default IntStream distinct() { return boxed().distinct().mapToInt(v -> v); }
    default void forEach(IntConsumer f) { for (Source s = source(); s.hasNext();) f.accept(s.next()); }
    default int sum() { int v = 0; for (Source s = source(); s.hasNext();) v += s.next(); return v; }
    default long count() { long n = 0; for (Source s = source(); s.hasNext(); s.next()) n++; return n; }
    default int reduce(int from, IntBinaryOperator f) { for (Source s = source(); s.hasNext();) from = f.applyAsInt(from, s.next()); return from; }
    default OptionalInt reduce(IntBinaryOperator f) { Source s = source(); if (!s.hasNext()) return OptionalInt.empty(); int at = s.next(); while (s.hasNext()) at = f.applyAsInt(at, s.next()); return OptionalInt.of(at); }
    default OptionalInt max() { return reduce((a, b) -> a >= b ? a : b); }
    default OptionalInt min() { return reduce((a, b) -> a <= b ? a : b); }
    default OptionalDouble average() { double v = 0; long n = 0; for (Source s = source(); s.hasNext(); n++) v += s.next(); return n == 0 ? OptionalDouble.empty() : OptionalDouble.of(v / n); }
    default OptionalInt findFirst() { Source s = source(); return s.hasNext() ? OptionalInt.of(s.next()) : OptionalInt.empty(); }
    default OptionalInt findAny() { return findFirst(); }
    default boolean anyMatch(IntPredicate p) { for (Source s = source(); s.hasNext();) if (p.test(s.next())) return true; return false; }
    default boolean noneMatch(IntPredicate p) { return !anyMatch(p); }
    default boolean allMatch(IntPredicate p) { return !anyMatch(v -> !p.test(v)); }
    default <R> Stream<R> mapToObj(IntFunction<? extends R> f) { Source s = source(); return Stream.over(new Iterator<R>() { public boolean hasNext() { return s.hasNext(); } public R next() { return f.apply(s.next()); } }); }
    default Stream<Integer> boxed() { return mapToObj(v -> Integer.valueOf(v)); }
    static IntStream range(int from, int to) { return over(new Source() { int i = from; public boolean hasNext() { return i < to; } public int next() { return i++; } }); }
    static IntStream rangeClosed(int from, int to) { return over(new Source() { long i = from; public boolean hasNext() { return i <= to; } public int next() { return (int) i++; } }); }
    static IntStream iterate(int seed, IntUnaryOperator f) { return over(new Source() { int at = seed; public boolean hasNext() { return true; } public int next() { int v = at; at = f.applyAsInt(at); return v; } }); }
    default DoubleStream mapToDouble(IntToDoubleFunction f) { Source s = source(); return DoubleStream.over(new DoubleStream.Source() { public boolean hasNext() { return s.hasNext(); } public double next() { return f.applyAsDouble(s.next()); } }); }
    default LongStream mapToLong(IntToLongFunction f) { Source s = source(); return LongStream.over(new LongStream.Source() { public boolean hasNext() { return s.hasNext(); } public long next() { return f.applyAsLong(s.next()); } }); }
    default DoubleStream asDoubleStream() { return mapToDouble(v -> v); }
}
