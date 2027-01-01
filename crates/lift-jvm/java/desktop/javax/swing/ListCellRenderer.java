package javax.swing;
public interface ListCellRenderer<E> {
    java.awt.Component getListCellRendererComponent(JList<? extends E> list, E value, int index, boolean selected, boolean focus);
}
