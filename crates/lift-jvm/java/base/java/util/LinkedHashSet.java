package java.util;
public class LinkedHashSet<E> extends HashSet<E> {
    public LinkedHashSet() { super(new LinkedHashMap<E, Boolean>()); }
    public LinkedHashSet(int n) { this(); }
    public LinkedHashSet(Collection<? extends E> c) { this(); for (E e : c) add(e); }
}
