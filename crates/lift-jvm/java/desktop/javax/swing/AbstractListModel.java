package javax.swing;
import javax.swing.event.*;
public abstract class AbstractListModel<E> implements ListModel<E> {
    private final java.util.ArrayList<ListDataListener> listeners = new java.util.ArrayList<>();
    public void addListDataListener(ListDataListener l) { listeners.add(l); }
    public void removeListDataListener(ListDataListener l) { listeners.remove(l); }
    protected void fireContentsChanged(Object source, int a, int b) { for (ListDataListener l : listeners) l.contentsChanged(new ListDataEvent(source, 0, a, b)); }
    protected void fireIntervalAdded(Object source, int a, int b) { for (ListDataListener l : listeners) l.intervalAdded(new ListDataEvent(source, 1, a, b)); }
    protected void fireIntervalRemoved(Object source, int a, int b) { for (ListDataListener l : listeners) l.intervalRemoved(new ListDataEvent(source, 2, a, b)); }
}
