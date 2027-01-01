package java.lang;
public interface Iterable<T> {
    java.util.Iterator<T> iterator();
    default void forEach(java.util.function.Consumer<? super T> c) { for (T t : this) c.accept(t); }
}
