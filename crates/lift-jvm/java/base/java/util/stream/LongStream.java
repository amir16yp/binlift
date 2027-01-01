package java.util.stream;
import java.util.*;
import java.util.function.*;
public interface LongStream {
    interface Source { boolean hasNext(); long next(); }
    Source source();
    static LongStream over(Source s) { return () -> s; }
    static LongStream of(long... a) { return over(new Source() { int i; public boolean hasNext() { return i < a.length; } public long next() { return a[i++]; } }); }
    default LongStream map(LongUnaryOperator f) { Source s = source(); return over(new Source() { public boolean hasNext() { return s.hasNext(); } public long next() { return f.applyAsLong(s.next()); } }); }
    default LongStream filter(LongPredicate p) {
        Source s = source();
        return over(new Source() {
            long held; boolean have;
            public boolean hasNext() { while (!have && s.hasNext()) { held = s.next(); have = p.test(held); } return have; }
            public long next() { hasNext(); have = false; return held; }
        });
    }
    default LongStream limit(long n) { Source s = source(); return over(new Source() { long left = n; public boolean hasNext() { return left > 0 && s.hasNext(); } public long next() { left--; return s.next(); } }); }
    default LongStream skip(long n) { Source s = source(); for (long k = 0; k < n && s.hasNext(); k++) s.next(); return over(s); }
    default long[] toArray() {
        long[] a = new long[16];
        int n = 0;
        for (Source s = source(); s.hasNext();) { if (n == a.length) a = Arrays.copyOf(a, n * 2); a[n++] = s.next(); }
        return Arrays.copyOf(a, n);
    }
    default LongStream sorted() { long[] a = toArray(); Arrays.sort(a); return of(a); }
    default LongStream distinct() { return boxed().distinct().mapToLong(v -> v); }
    default void forEach(LongConsumer f) { for (Source s = source(); s.hasNext();) f.accept(s.next()); }
    default long sum() { long v = 0; for (Source s = source(); s.hasNext();) v += s.next(); return v; }
    default long count() { long n = 0; for (Source s = source(); s.hasNext(); s.next()) n++; return n; }
    default long reduce(long from, LongBinaryOperator f) { for (Source s = source(); s.hasNext();) from = f.applyAsLong(from, s.next()); return from; }
    default OptionalLong reduce(LongBinaryOperator f) { Source s = source(); if (!s.hasNext()) return OptionalLong.empty(); long at = s.next(); while (s.hasNext()) at = f.applyAsLong(at, s.next()); return OptionalLong.of(at); }
    default OptionalLong max() { return reduce((a, b) -> a >= b ? a : b); }
    default OptionalLong min() { return reduce((a, b) -> a <= b ? a : b); }
    default OptionalDouble average() { double v = 0; long n = 0; for (Source s = source(); s.hasNext(); n++) v += s.next(); return n == 0 ? OptionalDouble.empty() : OptionalDouble.of(v / n); }
    default OptionalLong findFirst() { Source s = source(); return s.hasNext() ? OptionalLong.of(s.next()) : OptionalLong.empty(); }
    default OptionalLong findAny() { return findFirst(); }
    default boolean anyMatch(LongPredicate p) { for (Source s = source(); s.hasNext();) if (p.test(s.next())) return true; return false; }
    default boolean noneMatch(LongPredicate p) { return !anyMatch(p); }
    default boolean allMatch(LongPredicate p) { return !anyMatch(v -> !p.test(v)); }
    default <R> Stream<R> mapToObj(LongFunction<? extends R> f) { Source s = source(); return Stream.over(new Iterator<R>() { public boolean hasNext() { return s.hasNext(); } public R next() { return f.apply(s.next()); } }); }
    default Stream<Long> boxed() { return mapToObj(v -> Long.valueOf(v)); }
    static LongStream range(long from, long to) { return over(new Source() { long i = from; public boolean hasNext() { return i < to; } public long next() { return i++; } }); }
    static LongStream rangeClosed(long from, long to) { return range(from, to + 1); }
    default IntStream mapToInt(LongToIntFunction f) { Source s = source(); return IntStream.over(new IntStream.Source() { public boolean hasNext() { return s.hasNext(); } public int next() { return f.applyAsInt(s.next()); } }); }
}
