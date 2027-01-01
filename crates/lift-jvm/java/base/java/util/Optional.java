package java.util;
import java.util.function.*;
public final class Optional<T> {
    private final T value;
    private Optional(T v) { value = v; }
    public static <T> Optional<T> empty() { return new Optional<T>(null); }
    public static <T> Optional<T> of(T v) { return new Optional<T>(Objects.requireNonNull(v)); }
    public static <T> Optional<T> ofNullable(T v) { return new Optional<T>(v); }
    public boolean isPresent() { return value != null; }
    public boolean isEmpty() { return value == null; }
    public T get() { if (value == null) throw new NoSuchElementException("No value present"); return value; }
    public T orElseThrow() { return get(); }
    public <X extends Throwable> T orElseThrow(Supplier<? extends X> f) throws X { if (value == null) throw f.get(); return value; }
    public T orElse(T other) { return value != null ? value : other; }
    public T orElseGet(Supplier<? extends T> f) { return value != null ? value : f.get(); }
    public void ifPresent(Consumer<? super T> f) { if (value != null) f.accept(value); }
    public void ifPresentOrElse(Consumer<? super T> f, Runnable other) { if (value != null) f.accept(value); else other.run(); }
    public <U> Optional<U> map(Function<? super T, ? extends U> f) { return value == null ? Optional.<U>empty() : Optional.<U>ofNullable(f.apply(value)); }
    public <U> Optional<U> flatMap(Function<? super T, Optional<U>> f) { return value == null ? Optional.<U>empty() : f.apply(value); }
    public Optional<T> filter(Predicate<? super T> p) { return value != null && p.test(value) ? this : Optional.<T>empty(); }
    public String toString() { return value == null ? "Optional.empty" : "Optional[" + value + "]"; }
    public boolean equals(Object o) { return o instanceof Optional && Objects.equals(value, ((Optional<?>) o).value); }
    public int hashCode() { return Objects.hashCode(value); }
}
