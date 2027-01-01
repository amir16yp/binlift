package java.util;
public abstract class AbstractCollection<E> implements Collection<E> {
    public boolean add(E e) { throw new UnsupportedOperationException(); }
    public String toString() {
        StringBuilder b = new StringBuilder("[");
        for (E e : this) { if (b.length() > 1) b.append(", "); b.append(e == this ? "(this Collection)" : e); }
        return b.append(']').toString();
    }
}
