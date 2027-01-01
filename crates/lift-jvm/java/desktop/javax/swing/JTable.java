package javax.swing;
import java.awt.*;
import java.awt.event.*;
import javax.swing.event.*;
import javax.swing.table.*;
public class JTable extends JComponent implements TableModelListener {
    public static final int AUTO_RESIZE_OFF = 0;
    private TableModel model;
    private final DefaultListSelectionModel selection = new DefaultListSelectionModel();
    private final java.util.ArrayList<TableColumn> columns = new java.util.ArrayList<>();
    private final JTableHeader header = new JTableHeader(this);
    private final java.util.HashMap<Class<?>, TableCellRenderer> renderers = new java.util.HashMap<>();
    private int rowHeight, selectedColumn = -1, sortColumn = -1;
    private boolean descending, sorts, gridShown = true, autoResize = true;
    /* Where each row of the view is in the model, when sorted. */
    private int[] order;
    private int editRow = -1, editColumn = -1;
    private StringBuilder editing;
    private Color selectionBack = new Color(57, 105, 210), selectionFore = Color.white, grid = new Color(210, 210, 210);

    public JTable() { this(new DefaultTableModel()); }
    public JTable(TableModel m) {
        selection.from(selection);
        setFocusable(true);
        setBackground(Color.white);
        setModel(m);
    }
    public JTable(Object[][] data, Object[] names) { this(new DefaultTableModel(data, names)); }
    public JTable(int rows, int columns) { this(new DefaultTableModel(rows, columns)); }

    public TableModel getModel() { return model; }
    public void setModel(TableModel m) {
        if (model != null) model.removeTableModelListener(this);
        model = m;
        m.addTableModelListener(this);
        makeColumns();
    }
    private void makeColumns() {
        columns.clear();
        for (int i = 0; i < model.getColumnCount(); i++) columns.add(new TableColumn(i));
        selection.clearSelection();
        sortColumn = -1;
        order = null;
        editing = null;
        revalidate();
    }
    public void tableChanged(TableModelEvent e) {
        if (e.getFirstRow() == TableModelEvent.HEADER_ROW) { makeColumns(); return; }
        if (columns.size() != model.getColumnCount()) makeColumns();
        if (sortColumn >= 0) sort();
        selection.trim(model.getRowCount());
        editing = null;
        revalidate();
    }
    public int getRowCount() { return model.getRowCount(); }
    public int getColumnCount() { return columns.size(); }
    public String getColumnName(int c) { Object h = columns.get(c).getHeaderValue(); return h != null ? h.toString() : model.getColumnName(c); }
    public Class<?> getColumnClass(int c) { return model.getColumnClass(c); }
    public int convertRowIndexToModel(int row) { return order == null ? row : order[row]; }
    public int convertRowIndexToView(int row) {
        if (order == null) return row;
        for (int i = 0; i < order.length; i++) if (order[i] == row) return i;
        return -1;
    }
    public int convertColumnIndexToModel(int c) { return c; }
    public Object getValueAt(int row, int c) { return model.getValueAt(convertRowIndexToModel(row), c); }
    public void setValueAt(Object v, int row, int c) { model.setValueAt(v, convertRowIndexToModel(row), c); repaint(); }
    public boolean isCellEditable(int row, int c) { return model.isCellEditable(convertRowIndexToModel(row), c); }

    public ListSelectionModel getSelectionModel() { return selection; }
    public void setSelectionMode(int m) { selection.setSelectionMode(m); }
    public int getSelectedRow() { return selection.getMinSelectionIndex(); }
    public int[] getSelectedRows() { return selection.all(); }
    public int getSelectedRowCount() { return selection.all().length; }
    public int getSelectedColumn() { return selection.isSelectionEmpty() ? -1 : selectedColumn; }
    public boolean isRowSelected(int r) { return selection.isSelectedIndex(r); }
    public void setRowSelectionInterval(int a, int b) { selection.setSelectionInterval(a, b); repaint(); }
    public void addRowSelectionInterval(int a, int b) { selection.addSelectionInterval(a, b); repaint(); }
    public void clearSelection() { selection.clearSelection(); repaint(); }
    public void selectAll() { if (getRowCount() > 0) setRowSelectionInterval(0, getRowCount() - 1); }

    public TableColumnModel getColumnModel() {
        return new TableColumnModel() {
            public TableColumn getColumn(int i) { return columns.get(i); }
            public int getColumnCount() { return columns.size(); }
        };
    }
    public JTableHeader getTableHeader() { return header; }
    public void setRowHeight(int h) { rowHeight = h; revalidate(); }
    public int getRowHeight() { return rowHeight > 0 ? rowHeight : used().getSize() + 6; }
    public void setAutoCreateRowSorter(boolean b) { sorts = b; }
    public void setAutoResizeMode(int mode) { autoResize = mode != AUTO_RESIZE_OFF; revalidate(); }
    public void setFillsViewportHeight(boolean b) {}
    public void setShowGrid(boolean b) { gridShown = b; repaint(); }
    public void setGridColor(Color c) { grid = c; repaint(); }
    public Color getSelectionBackground() { return selectionBack; }
    public Color getSelectionForeground() { return selectionFore; }
    public void setSelectionBackground(Color c) { selectionBack = c; repaint(); }
    public void setSelectionForeground(Color c) { selectionFore = c; repaint(); }
    public void setDefaultRenderer(Class<?> type, TableCellRenderer r) { renderers.put(type, r); repaint(); }

    /** A column's share of the width. */
    public int columnWidth(int c) {
        int all = 0;
        for (TableColumn col : columns) all += col.getPreferredWidth();
        if (!autoResize || getWidth() <= 0) return columns.get(c).getPreferredWidth();
        int before = 0;
        for (int i = 0; i < c; i++) before += columns.get(i).getPreferredWidth();
        return (int) ((long) (before + columns.get(c).getPreferredWidth()) * getWidth() / all - (long) before * getWidth() / all);
    }
    private int columnAt(int x) {
        for (int c = 0, at = 0; c < columns.size(); c++) {
            at += columnWidth(c);
            if (x < at) return c;
        }
        return -1;
    }
    public int columnAtPoint(Point p) { return columnAt(p.x); }
    public int rowAtPoint(Point p) { int r = p.y / getRowHeight(); return p.y >= 0 && r < getRowCount() ? r : -1; }
    public Dimension getPreferredSize() {
        if (isPreferredSizeSet()) return super.getPreferredSize();
        int w = 0;
        for (TableColumn col : columns) w += col.getPreferredWidth();
        return new Dimension(Math.max(w, 20), getRowHeight() * model.getRowCount());
    }
    public Dimension getPreferredScrollableViewportSize() { return getPreferredSize(); }

    public String sortMark(int c) { return c != sortColumn ? "" : descending ? " \u25bc" : " \u25b2"; }
    public void sortAt(int x) {
        int c = columnAt(x);
        if (!sorts || c < 0) return;
        descending = c == sortColumn && !descending;
        sortColumn = c;
        selection.clearSelection();
        sort();
        repaint();
    }
    @SuppressWarnings("unchecked") private void sort() {
        java.util.ArrayList<Integer> rows = new java.util.ArrayList<>();
        for (int i = 0; i < model.getRowCount(); i++) rows.add(i);
        int c = sortColumn;
        java.util.Collections.sort(rows, (a, b) -> {
            Object x = model.getValueAt(a, c), y = model.getValueAt(b, c);
            int n = x == null ? (y == null ? 0 : -1) : y == null ? 1
                : x instanceof Comparable && x.getClass() == y.getClass() ? ((Comparable<Object>) x).compareTo(y) : x.toString().compareTo(y.toString());
            return descending ? -n : n;
        });
        order = new int[rows.size()];
        for (int i = 0; i < order.length; i++) order[i] = rows.get(i);
    }

    /* ---- editing: a double click, or typing, on a cell that allows it ---- */
    public boolean isEditing() { return editing != null; }
    public boolean editCellAt(int row, int c) {
        stopEditing();
        if (row < 0 || c < 0 || !isCellEditable(row, c) || getColumnClass(c) == Boolean.class) return false;
        editRow = row;
        editColumn = c;
        Object v = getValueAt(row, c);
        editing = new StringBuilder(v == null ? "" : v.toString());
        repaint();
        return true;
    }
    public void stopEditing() {
        if (editing == null) return;
        String s = editing.toString();
        editing = null;
        Class<?> type = getColumnClass(editColumn);
        Object value = s;
        try {
            if (type == Integer.class) value = Integer.valueOf(s.trim());
            else if (type == Long.class) value = Long.valueOf(s.trim());
            else if (type == Double.class || type == Number.class) value = Double.valueOf(s.trim());
        } catch (NumberFormatException e) { return; }
        setValueAt(value, editRow, editColumn);
    }
    protected void grabbed(int x, int y, int clicks) {
        int r = y / getRowHeight(), c = columnAt(x);
        if (editing != null && (r != editRow || c != editColumn)) stopEditing();
        if (r < 0 || r >= getRowCount() || c < 0) return;
        selectedColumn = c;
        selection.pick(r, (InputEvent.held & 1) != 0, (InputEvent.held & 10) != 0);
        if (getColumnClass(c) == Boolean.class && isCellEditable(r, c)) setValueAt(!Boolean.TRUE.equals(getValueAt(r, c)), r, c);
        else if (clicks == 2) editCellAt(r, c);
        repaint();
    }
    protected void keyed(int code, char ch) {
        if (editing != null) {
            if (ch == 10) stopEditing();
            else if (code == KeyEvent.VK_ESCAPE) editing = null;
            else if (ch == 8) { if (editing.length() > 0) editing.setLength(editing.length() - 1); }
            else if (ch != 0xffff && ch >= ' ') editing.append(ch);
            repaint();
            return;
        }
        int n = getRowCount(), at = selection.getLeadSelectionIndex();
        if (n == 0) return;
        if (code == KeyEvent.VK_UP || code == KeyEvent.VK_DOWN) {
            int to = Math.max(0, Math.min(n - 1, at + (code == KeyEvent.VK_UP ? -1 : 1)));
            selection.pick(to, (InputEvent.held & 1) != 0, false);
            if (getParent() instanceof JScrollPane) ((JScrollPane) getParent()).reveal(to * getRowHeight(), getRowHeight());
        } else if (code == KeyEvent.VK_LEFT) selectedColumn = Math.max(0, selectedColumn - 1);
        else if (code == KeyEvent.VK_RIGHT) selectedColumn = Math.min(getColumnCount() - 1, selectedColumn + 1);
        else if ((InputEvent.held & 10) == 0 && ch != 0xffff && ch >= ' ' && at >= 0 && editCellAt(at, Math.max(0, selectedColumn))) {
            editing.setLength(0);
            editing.append(ch);
        }
        repaint();
    }
    protected void paintComponent(Graphics g) {
        int h = getRowHeight();
        g.setColor(getBackground());
        g.fillRect(0, 0, getWidth(), getHeight());
        FontMetrics m = g.getFontMetrics(used());
        boolean was = quiet(true);
        for (int r = 0; r < getRowCount(); r++) {
            boolean chosen = selection.isSelectedIndex(r);
            if (chosen) {
                g.setColor(selectionBack);
                g.fillRect(0, r * h, getWidth(), h);
            }
            int x = 0;
            for (int c = 0; c < columns.size(); c++) {
                int w = columnWidth(c);
                Object v = getValueAt(r, c);
                TableCellRenderer renderer = columns.get(c).getCellRenderer();
                if (renderer == null) renderer = renderers.get(getColumnClass(c));
                if (editing != null && r == editRow && c == editColumn) {
                    Graphics cell = g.create(x, r * h, w, h);
                    cell.setColor(Color.white);
                    cell.fillRect(0, 0, w, h);
                    cell.setColor(Color.black);
                    cell.drawRect(0, 0, w - 1, h - 1);
                    cell.setFont(used());
                    cell.drawString(editing.toString(), 4, (h + m.getAscent() - m.getDescent()) / 2);
                    cell.fillRect(5 + m.stringWidth(editing.toString()), 3, 1, h - 6);
                    cell.dispose();
                } else if (renderer != null) {
                    renderer.getTableCellRendererComponent(this, v, chosen, false, r, c).stampAt(g, x, r * h, w, h);
                } else {
                    Graphics cell = g.create(x, r * h, w, h);
                    cell.setColor(chosen ? selectionFore : getForeground());
                    cell.setFont(used());
                    if (getColumnClass(c) == Boolean.class) {
                        int s = 12, bx = (w - s) / 2, by = (h - s) / 2;
                        cell.drawRect(bx, by, s, s);
                        if (Boolean.TRUE.equals(v)) { cell.drawLine(bx + 2, by + 6, bx + 5, by + 9); cell.drawLine(bx + 5, by + 9, bx + 10, by + 3); }
                    } else if (v != null) {
                        String s = v.toString();
                        cell.drawString(s, v instanceof Number ? w - m.stringWidth(s) - 5 : 4, (h + m.getAscent() - m.getDescent()) / 2);
                    }
                    cell.dispose();
                }
                x += w;
            }
        }
        quiet(was);
        if (!gridShown) return;
        g.setColor(grid);
        for (int r = 0; r < getRowCount(); r++) g.drawLine(0, r * h + h - 1, getWidth(), r * h + h - 1);
        for (int c = 0, x = 0; c < columns.size(); c++) {
            x += columnWidth(c);
            g.drawLine(x - 1, 0, x - 1, getRowCount() * h - 1);
        }
    }
}
