package java.util.function;
public interface Function<T, R> {
R apply(T t);
default <V> Function<T, V> andThen(Function<? super R, ? extends V> n) { return t -> n.apply(apply(t)); }
default <V> Function<V, R> compose(Function<? super V, ? extends T> b) { return v -> apply(b.apply(v)); }
static <T> Function<T, T> identity() { return t -> t; }
}
