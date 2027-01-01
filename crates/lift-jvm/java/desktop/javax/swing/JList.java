package javax.swing;
import java.awt.*;
import java.awt.event.*;
import javax.swing.event.*;
public class JList<E> extends JComponent {
    public static final int VERTICAL = 0, VERTICAL_WRAP = 1, HORIZONTAL_WRAP = 2;
    private ListModel<E> model;
    private final DefaultListSelectionModel selection = new DefaultListSelectionModel();
    private ListCellRenderer<? super E> renderer;
    private int cellHeight = -1, cellWidth = -1, visibleRows = 8;
    private Color selectionBack = new Color(57, 105, 210), selectionFore = Color.white;
    private final ListDataListener watch = new ListDataListener() {
        public void intervalAdded(ListDataEvent e) { repaint(); }
        public void intervalRemoved(ListDataEvent e) { selection.trim(model.getSize()); repaint(); }
        public void contentsChanged(ListDataEvent e) { repaint(); }
    };
    public JList() { this(new DefaultListModel<E>()); }
    public JList(ListModel<E> m) {
        selection.from(this);
        setFocusable(true);
        setBackground(Color.white);
        setModel(m);
    }
    public JList(E[] items) { this(); setListData(items); }
    public JList(java.util.Vector<? extends E> items) { this(); setListData(items); }
    public ListModel<E> getModel() { return model; }
    public void setModel(ListModel<E> m) {
        if (model != null) model.removeListDataListener(watch);
        model = m;
        m.addListDataListener(watch);
        selection.clearSelection();
        revalidate();
    }
    public void setListData(E[] items) {
        DefaultListModel<E> m = new DefaultListModel<>();
        for (E e : items) m.addElement(e);
        setModel(m);
    }
    public void setListData(java.util.Vector<? extends E> items) {
        DefaultListModel<E> m = new DefaultListModel<>();
        for (E e : items) m.addElement(e);
        setModel(m);
    }
    public ListSelectionModel getSelectionModel() { return selection; }
    public void addListSelectionListener(ListSelectionListener l) { selection.addListSelectionListener(l); }
    public void setSelectionMode(int m) { selection.setSelectionMode(m); }
    public int getSelectionMode() { return selection.getSelectionMode(); }
    public int getSelectedIndex() { return selection.getMinSelectionIndex(); }
    public int[] getSelectedIndices() { return selection.all(); }
    public E getSelectedValue() { int i = getSelectedIndex(); return i < 0 ? null : model.getElementAt(i); }
    public java.util.List<E> getSelectedValuesList() {
        java.util.ArrayList<E> out = new java.util.ArrayList<>();
        for (int i : selection.all()) out.add(model.getElementAt(i));
        return out;
    }
    public boolean isSelectedIndex(int i) { return selection.isSelectedIndex(i); }
    public boolean isSelectionEmpty() { return selection.isSelectionEmpty(); }
    public void clearSelection() { selection.clearSelection(); repaint(); }
    public void setSelectedIndex(int i) { if (i >= 0 && i < model.getSize()) selection.setSelectionInterval(i, i); repaint(); }
    public void setSelectedIndices(int[] all) {
        selection.clearSelection();
        for (int i : all) if (i >= 0 && i < model.getSize()) selection.addSelectionInterval(i, i);
        repaint();
    }
    public void setSelectionInterval(int a, int b) { selection.setSelectionInterval(a, b); repaint(); }
    public void addSelectionInterval(int a, int b) { selection.addSelectionInterval(a, b); repaint(); }
    public void setSelectedValue(Object value, boolean scroll) {
        for (int i = 0; i < model.getSize(); i++)
            if (java.util.Objects.equals(model.getElementAt(i), value)) {
                setSelectedIndex(i);
                if (scroll) ensureIndexIsVisible(i);
                return;
            }
        clearSelection();
    }
    public void setCellRenderer(ListCellRenderer<? super E> r) { renderer = r; revalidate(); }
    public void setFixedCellHeight(int h) { cellHeight = h; revalidate(); }
    public void setFixedCellWidth(int w) { cellWidth = w; revalidate(); }
    public void setVisibleRowCount(int n) { visibleRows = n; revalidate(); }
    public int getVisibleRowCount() { return visibleRows; }
    public void setLayoutOrientation(int o) {}
    public Color getSelectionBackground() { return selectionBack; }
    public Color getSelectionForeground() { return selectionFore; }
    public void setSelectionBackground(Color c) { selectionBack = c; repaint(); }
    public void setSelectionForeground(Color c) { selectionFore = c; repaint(); }
    private int row() { return cellHeight > 0 ? cellHeight : used().getSize() + 6; }
    public int locationToIndex(Point p) { return model.getSize() == 0 ? -1 : Math.max(0, Math.min(model.getSize() - 1, p.y / row())); }
    public Rectangle getCellBounds(int a, int b) { return new Rectangle(0, Math.min(a, b) * row(), getWidth(), (Math.abs(b - a) + 1) * row()); }
    public void ensureIndexIsVisible(int i) { if (getParent() instanceof JScrollPane) ((JScrollPane) getParent()).reveal(i * row(), row()); }
    public Dimension getPreferredSize() {
        if (isPreferredSizeSet()) return super.getPreferredSize();
        int w = cellWidth > 0 ? cellWidth : 80;
        if (cellWidth <= 0) for (int i = 0; i < model.getSize(); i++) w = Math.max(w, widthOf(String.valueOf(model.getElementAt(i))) + 12);
        return new Dimension(w, row() * Math.max(1, model.getSize()));
    }
    protected void grabbed(int x, int y, int clicks) {
        int i = y / row();
        if (i >= 0 && i < model.getSize()) selection.pick(i, (InputEvent.held & 1) != 0, (InputEvent.held & 10) != 0);
        repaint();
    }
    protected void keyed(int code, char c) {
        int n = model.getSize(), at = selection.getLeadSelectionIndex(), to;
        if (code == KeyEvent.VK_UP) to = at - 1;
        else if (code == KeyEvent.VK_DOWN) to = at + 1;
        else if (code == KeyEvent.VK_HOME) to = 0;
        else if (code == KeyEvent.VK_END) to = n - 1;
        else return;
        if (n == 0) return;
        to = Math.max(0, Math.min(n - 1, to));
        selection.pick(to, (InputEvent.held & 1) != 0, false);
        ensureIndexIsVisible(to);
        repaint();
    }
    protected void paintComponent(Graphics g) {
        int h = row();
        g.setColor(getBackground());
        g.fillRect(0, 0, getWidth(), getHeight());
        FontMetrics m = g.getFontMetrics(used());
        g.setFont(used());
        boolean was = quiet(true);
        for (int i = 0; i < model.getSize(); i++) {
            boolean chosen = selection.isSelectedIndex(i);
            E value = model.getElementAt(i);
            if (renderer != null) {
                renderer.getListCellRendererComponent(this, value, i, chosen, hasFocus() && i == selection.getLeadSelectionIndex()).stampAt(g, 0, i * h, getWidth(), h);
                continue;
            }
            if (chosen) {
                g.setColor(selectionBack);
                g.fillRect(0, i * h, getWidth(), h);
            }
            g.setColor(chosen ? selectionFore : getForeground());
            g.drawString(String.valueOf(value), 4, i * h + (h + m.getAscent() - m.getDescent()) / 2);
        }
        quiet(was);
    }
}
