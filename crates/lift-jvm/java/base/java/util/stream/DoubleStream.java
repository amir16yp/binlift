package java.util.stream;
import java.util.*;
import java.util.function.*;
public interface DoubleStream {
    interface Source { boolean hasNext(); double next(); }
    Source source();
    static DoubleStream over(Source s) { return () -> s; }
    static DoubleStream of(double... a) { return over(new Source() { int i; public boolean hasNext() { return i < a.length; } public double next() { return a[i++]; } }); }
    default DoubleStream map(DoubleUnaryOperator f) { Source s = source(); return over(new Source() { public boolean hasNext() { return s.hasNext(); } public double next() { return f.applyAsDouble(s.next()); } }); }
    default DoubleStream filter(DoublePredicate p) {
        Source s = source();
        return over(new Source() {
            double held; boolean have;
            public boolean hasNext() { while (!have && s.hasNext()) { held = s.next(); have = p.test(held); } return have; }
            public double next() { hasNext(); have = false; return held; }
        });
    }
    default DoubleStream limit(long n) { Source s = source(); return over(new Source() { long left = n; public boolean hasNext() { return left > 0 && s.hasNext(); } public double next() { left--; return s.next(); } }); }
    default DoubleStream skip(long n) { Source s = source(); for (long k = 0; k < n && s.hasNext(); k++) s.next(); return over(s); }
    default double[] toArray() {
        double[] a = new double[16];
        int n = 0;
        for (Source s = source(); s.hasNext();) { if (n == a.length) a = Arrays.copyOf(a, n * 2); a[n++] = s.next(); }
        return Arrays.copyOf(a, n);
    }
    default DoubleStream sorted() { double[] a = toArray(); Arrays.sort(a); return of(a); }
    default DoubleStream distinct() { return boxed().distinct().mapToDouble(v -> v); }
    default void forEach(DoubleConsumer f) { for (Source s = source(); s.hasNext();) f.accept(s.next()); }
    default double sum() { double v = 0; for (Source s = source(); s.hasNext();) v += s.next(); return v; }
    default long count() { long n = 0; for (Source s = source(); s.hasNext(); s.next()) n++; return n; }
    default double reduce(double from, DoubleBinaryOperator f) { for (Source s = source(); s.hasNext();) from = f.applyAsDouble(from, s.next()); return from; }
    default OptionalDouble reduce(DoubleBinaryOperator f) { Source s = source(); if (!s.hasNext()) return OptionalDouble.empty(); double at = s.next(); while (s.hasNext()) at = f.applyAsDouble(at, s.next()); return OptionalDouble.of(at); }
    default OptionalDouble max() { return reduce((a, b) -> a >= b ? a : b); }
    default OptionalDouble min() { return reduce((a, b) -> a <= b ? a : b); }
    default OptionalDouble average() { double v = 0; long n = 0; for (Source s = source(); s.hasNext(); n++) v += s.next(); return n == 0 ? OptionalDouble.empty() : OptionalDouble.of(v / n); }
    default OptionalDouble findFirst() { Source s = source(); return s.hasNext() ? OptionalDouble.of(s.next()) : OptionalDouble.empty(); }
    default OptionalDouble findAny() { return findFirst(); }
    default boolean anyMatch(DoublePredicate p) { for (Source s = source(); s.hasNext();) if (p.test(s.next())) return true; return false; }
    default boolean noneMatch(DoublePredicate p) { return !anyMatch(p); }
    default boolean allMatch(DoublePredicate p) { return !anyMatch(v -> !p.test(v)); }
    default <R> Stream<R> mapToObj(DoubleFunction<? extends R> f) { Source s = source(); return Stream.over(new Iterator<R>() { public boolean hasNext() { return s.hasNext(); } public R next() { return f.apply(s.next()); } }); }
    default Stream<Double> boxed() { return mapToObj(v -> Double.valueOf(v)); }
    default IntStream mapToInt(DoubleToIntFunction f) { Source s = source(); return IntStream.over(new IntStream.Source() { public boolean hasNext() { return s.hasNext(); } public int next() { return f.applyAsInt(s.next()); } }); }
}
