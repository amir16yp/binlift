package java.util.stream;
import java.util.*;
import java.util.function.*;
public final class Collectors {
    private static <T, A, R> Collector<T, A, R> of(Supplier<A> s, BiConsumer<A, T> a, Function<A, R> f) {
        return new Collector<T, A, R>() {
            public Supplier<A> supplier() { return s; }
            public BiConsumer<A, T> accumulator() { return a; }
            public Function<A, R> finisher() { return f; }
        };
    }
    public static <T> Collector<T, ?, List<T>> toList() { return Collectors.<T, List<T>, List<T>>of(ArrayList::new, List::add, l -> l); }
    public static <T> Collector<T, ?, List<T>> toUnmodifiableList() { return toList(); }
    public static <T> Collector<T, ?, Set<T>> toSet() { return Collectors.<T, Set<T>, Set<T>>of(HashSet::new, Set::add, s -> s); }
    public static <T, C extends Collection<T>> Collector<T, ?, C> toCollection(Supplier<C> make) { return Collectors.<T, C, C>of(make, (c, t) -> c.add(t), c -> c); }
    public static Collector<CharSequence, ?, String> joining() { return joining("", "", ""); }
    public static Collector<CharSequence, ?, String> joining(CharSequence by) { return joining(by, "", ""); }
    public static Collector<CharSequence, ?, String> joining(CharSequence by, CharSequence head, CharSequence tail) {
        return Collectors.<CharSequence, List<CharSequence>, String>of(ArrayList::new, List::add, l -> {
            StringBuilder b = new StringBuilder().append(head);
            for (int i = 0; i < l.size(); i++) { if (i > 0) b.append(by); b.append(l.get(i)); }
            return b.append(tail).toString();
        });
    }
    public static <T, K, U> Collector<T, ?, Map<K, U>> toMap(Function<? super T, ? extends K> key, Function<? super T, ? extends U> value) {
        return Collectors.<T, Map<K, U>, Map<K, U>>of(HashMap::new, (m, t) -> {
            K k = key.apply(t);
            if (m.containsKey(k)) throw new IllegalStateException("Duplicate key " + k);
            m.put(k, value.apply(t));
        }, m -> m);
    }
    public static <T, K, U> Collector<T, ?, Map<K, U>> toMap(Function<? super T, ? extends K> key, Function<? super T, ? extends U> value, BinaryOperator<U> both) {
        return Collectors.<T, Map<K, U>, Map<K, U>>of(HashMap::new, (m, t) -> m.merge(key.apply(t), value.apply(t), both), m -> m);
    }
    public static <T> Collector<T, ?, Long> counting() { return Collectors.<T, long[], Long>of(() -> new long[1], (n, t) -> n[0]++, n -> n[0]); }
    public static <T> Collector<T, ?, Integer> summingInt(ToIntFunction<? super T> f) { return Collectors.<T, int[], Integer>of(() -> new int[1], (n, t) -> n[0] += f.applyAsInt(t), n -> n[0]); }
    public static <T> Collector<T, ?, Double> averagingInt(ToIntFunction<? super T> f) { return Collectors.<T, double[], Double>of(() -> new double[2], (n, t) -> { n[0] += f.applyAsInt(t); n[1]++; }, n -> n[1] == 0 ? 0 : n[0] / n[1]); }
    public static <T, U, A, R> Collector<T, ?, R> mapping(Function<? super T, ? extends U> f, Collector<? super U, A, R> then) {
        BiConsumer<A, ? super U> add = then.accumulator();
        @SuppressWarnings("unchecked") BiConsumer<A, U> put = (BiConsumer<A, U>) add;
        return Collectors.<T, A, R>of(then.supplier(), (a, t) -> put.accept(a, f.apply(t)), then.finisher());
    }
    public static <T, K> Collector<T, ?, Map<K, List<T>>> groupingBy(Function<? super T, ? extends K> key) { return groupingBy(key, Collectors.<T>toList()); }
    public static <T, K, A, D> Collector<T, ?, Map<K, D>> groupingBy(Function<? super T, ? extends K> key, Collector<? super T, A, D> then) {
        Supplier<Map<K, D>> make = HashMap::new;
        return groupingBy(key, make, then);
    }
    @SuppressWarnings("unchecked") public static <T, K, A, D, M extends Map<K, D>> Collector<T, ?, M> groupingBy(Function<? super T, ? extends K> key, Supplier<M> make, Collector<? super T, A, D> then) {
        BiConsumer<A, T> add = (BiConsumer<A, T>) then.accumulator();
        return Collectors.<T, Map<K, A>, M>of(HashMap::new, (m, t) -> add.accept(m.computeIfAbsent(key.apply(t), k -> then.supplier().get()), t), m -> {
            M out = make.get();
            for (Map.Entry<K, A> e : m.entrySet()) out.put(e.getKey(), then.finisher().apply(e.getValue()));
            return out;
        });
    }
}
