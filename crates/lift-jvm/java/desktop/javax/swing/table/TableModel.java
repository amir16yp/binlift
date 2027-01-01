package javax.swing.table;
import javax.swing.event.TableModelListener;
public interface TableModel {
    int getRowCount();
    int getColumnCount();
    String getColumnName(int column);
    Class<?> getColumnClass(int column);
    boolean isCellEditable(int row, int column);
    Object getValueAt(int row, int column);
    void setValueAt(Object value, int row, int column);
    void addTableModelListener(TableModelListener l);
    void removeTableModelListener(TableModelListener l);
}
