package java.util.concurrent;
/** Goes over a copy, so that the list may change meanwhile. */
public class CopyOnWriteArrayList<E> extends java.util.ArrayList<E> {
    public CopyOnWriteArrayList() {}
    public CopyOnWriteArrayList(java.util.Collection<? extends E> c) { super(c); }
    public java.util.Iterator<E> iterator() {
        Object[] then = toArray();
        return new java.util.Iterator<E>() {
            int i;
            public boolean hasNext() { return i < then.length; }
            @SuppressWarnings("unchecked") public E next() { return (E) then[i++]; }
        };
    }
}
