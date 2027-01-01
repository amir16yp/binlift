package java.util;
public class Vector<E> extends ArrayList<E> {
    public Vector() {}
    public Vector(int n) { super(n); }
    public Vector(Collection<? extends E> c) { super(c); }
    public void addElement(E e) { add(e); }
    public E elementAt(int i) { return get(i); }
    public E firstElement() { return getFirst(); }
    public E lastElement() { return getLast(); }
    public void removeAllElements() { clear(); }
    public void removeElementAt(int i) { remove(i); }
}
