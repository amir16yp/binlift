package java.util.function;
public interface Consumer<T> {
void accept(T t); default Consumer<T> andThen(Consumer<? super T> n) { return t -> { accept(t); n.accept(t); }; }
}
