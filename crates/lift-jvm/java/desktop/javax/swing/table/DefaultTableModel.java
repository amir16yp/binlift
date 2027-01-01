package javax.swing.table;
import java.util.Vector;
public class DefaultTableModel extends AbstractTableModel {
    private final java.util.ArrayList<Object> names = new java.util.ArrayList<>();
    private final java.util.ArrayList<Object[]> rows = new java.util.ArrayList<>();
    public DefaultTableModel() {}
    public DefaultTableModel(int rowCount, int columns) {
        for (int i = 0; i < columns; i++) names.add(null);
        setRowCount(rowCount);
    }
    public DefaultTableModel(Object[] columns, int rowCount) {
        for (Object c : columns) names.add(c);
        setRowCount(rowCount);
    }
    public DefaultTableModel(Object[][] data, Object[] columns) {
        for (Object c : columns) names.add(c);
        for (Object[] row : data) addRow(row);
    }
    public DefaultTableModel(Vector<?> columns, int rowCount) {
        for (Object c : columns) names.add(c);
        setRowCount(rowCount);
    }
    public int getRowCount() { return rows.size(); }
    public int getColumnCount() { return names.size(); }
    public String getColumnName(int c) { return names.get(c) == null ? super.getColumnName(c) : names.get(c).toString(); }
    public boolean isCellEditable(int row, int column) { return true; }
    public Object getValueAt(int row, int column) { return rows.get(row)[column]; }
    public void setValueAt(Object v, int row, int column) { rows.get(row)[column] = v; fireTableCellUpdated(row, column); }
    private Object[] fit(Object[] from) {
        Object[] row = new Object[names.size()];
        if (from != null) for (int i = 0; i < row.length && i < from.length; i++) row[i] = from[i];
        return row;
    }
    public void addRow(Object[] row) { insertRow(rows.size(), row); }
    public void addRow(Vector<?> row) { addRow(row.toArray()); }
    public void insertRow(int at, Object[] row) { rows.add(at, fit(row)); fireTableRowsInserted(at, at); }
    public void removeRow(int at) { rows.remove(at); fireTableRowsDeleted(at, at); }
    public void setRowCount(int n) {
        while (rows.size() > n) rows.remove(rows.size() - 1);
        while (rows.size() < n) rows.add(fit(null));
        fireTableDataChanged();
    }
    public void addColumn(Object name) {
        names.add(name);
        for (int i = 0; i < rows.size(); i++) rows.set(i, fit(rows.get(i)));
        fireTableStructureChanged();
    }
    public void setColumnIdentifiers(Object[] all) {
        names.clear();
        for (Object c : all) names.add(c);
        for (int i = 0; i < rows.size(); i++) rows.set(i, fit(rows.get(i)));
        fireTableStructureChanged();
    }
}
