package javax.swing;
import java.util.ArrayList;
public class DefaultListModel<E> extends AbstractListModel<E> {
    private final ArrayList<E> all = new ArrayList<>();
    public int getSize() { return all.size(); }
    public int size() { return all.size(); }
    public boolean isEmpty() { return all.isEmpty(); }
    public E getElementAt(int i) { return all.get(i); }
    public E get(int i) { return all.get(i); }
    public E elementAt(int i) { return all.get(i); }
    public E firstElement() { return all.get(0); }
    public E lastElement() { return all.get(all.size() - 1); }
    public boolean contains(Object o) { return all.contains(o); }
    public int indexOf(Object o) { return all.indexOf(o); }
    public void addElement(E e) { add(all.size(), e); }
    public void add(int i, E e) { all.add(i, e); fireIntervalAdded(this, i, i); }
    public void insertElementAt(E e, int i) { add(i, e); }
    public E set(int i, E e) { E was = all.set(i, e); fireContentsChanged(this, i, i); return was; }
    public void setElementAt(E e, int i) { set(i, e); }
    public E remove(int i) { E was = all.remove(i); fireIntervalRemoved(this, i, i); return was; }
    public void removeElementAt(int i) { remove(i); }
    public boolean removeElement(Object o) { int i = all.indexOf(o); if (i >= 0) remove(i); return i >= 0; }
    public void removeAllElements() { int n = all.size(); all.clear(); if (n > 0) fireIntervalRemoved(this, 0, n - 1); }
    public void clear() { removeAllElements(); }
    public String toString() { return all.toString(); }
}
