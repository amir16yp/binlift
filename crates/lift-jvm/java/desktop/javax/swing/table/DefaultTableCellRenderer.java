package javax.swing.table;
import java.awt.*;
import javax.swing.*;
public class DefaultTableCellRenderer extends JLabel implements TableCellRenderer {
    public Component getTableCellRendererComponent(JTable table, Object value, boolean selected, boolean focus, int row, int column) {
        setOpaque(true);
        setBackground(selected ? table.getSelectionBackground() : table.getBackground());
        setForeground(selected ? table.getSelectionForeground() : table.getForeground());
        setFont(table.getFont());
        setValue(value);
        return this;
    }
    protected void setValue(Object value) { setText(value == null ? "" : value.toString()); }
}
