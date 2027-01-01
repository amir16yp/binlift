package javax.swing.table;
import javax.swing.event.*;
public abstract class AbstractTableModel implements TableModel {
    private final java.util.ArrayList<TableModelListener> listeners = new java.util.ArrayList<>();
    public void addTableModelListener(TableModelListener l) { listeners.add(l); }
    public void removeTableModelListener(TableModelListener l) { listeners.remove(l); }
    public String getColumnName(int column) {
        String name = "";
        for (int c = column; c >= 0; c = c / 26 - 1) name = (char) ('A' + c % 26) + name;
        return name;
    }
    public Class<?> getColumnClass(int column) { return Object.class; }
    public boolean isCellEditable(int row, int column) { return false; }
    public void setValueAt(Object value, int row, int column) {}
    public int findColumn(String name) {
        for (int i = 0; i < getColumnCount(); i++) if (name.equals(getColumnName(i))) return i;
        return -1;
    }
    public void fireTableChanged(TableModelEvent e) { for (int i = listeners.size() - 1; i >= 0; i--) listeners.get(i).tableChanged(e); }
    public void fireTableDataChanged() { fireTableChanged(new TableModelEvent(this)); }
    public void fireTableStructureChanged() { fireTableChanged(new TableModelEvent(this, TableModelEvent.HEADER_ROW)); }
    public void fireTableRowsInserted(int a, int b) { fireTableChanged(new TableModelEvent(this, a, b, -1, TableModelEvent.INSERT)); }
    public void fireTableRowsUpdated(int a, int b) { fireTableChanged(new TableModelEvent(this, a, b, -1, TableModelEvent.UPDATE)); }
    public void fireTableRowsDeleted(int a, int b) { fireTableChanged(new TableModelEvent(this, a, b, -1, TableModelEvent.DELETE)); }
    public void fireTableCellUpdated(int row, int column) { fireTableChanged(new TableModelEvent(this, row, row, column, TableModelEvent.UPDATE)); }
}
