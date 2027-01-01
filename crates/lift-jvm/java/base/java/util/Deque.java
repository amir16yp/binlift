package java.util;
public interface Deque<E> extends Queue<E> {
    void addFirst(E e);
    void addLast(E e);
    default boolean offerFirst(E e) { addFirst(e); return true; }
    default boolean offerLast(E e) { addLast(e); return true; }
    E pollFirst();
    E pollLast();
    E peekFirst();
    E peekLast();
    default E removeFirst() { if (isEmpty()) throw new NoSuchElementException(); return pollFirst(); }
    default E removeLast() { if (isEmpty()) throw new NoSuchElementException(); return pollLast(); }
    default E getFirst() { if (isEmpty()) throw new NoSuchElementException(); return peekFirst(); }
    default E getLast() { if (isEmpty()) throw new NoSuchElementException(); return peekLast(); }
    default void push(E e) { addFirst(e); }
    default E pop() { return removeFirst(); }
    default boolean offer(E e) { addLast(e); return true; }
    default E poll() { return pollFirst(); }
    default E peek() { return peekFirst(); }
    Iterator<E> descendingIterator();
}
