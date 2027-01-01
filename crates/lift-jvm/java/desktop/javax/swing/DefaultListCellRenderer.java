package javax.swing;
import java.awt.*;
public class DefaultListCellRenderer extends JLabel implements ListCellRenderer<Object> {
    public Component getListCellRendererComponent(JList<? extends Object> list, Object value, int index, boolean selected, boolean focus) {
        setOpaque(true);
        setBackground(selected ? list.getSelectionBackground() : list.getBackground());
        setForeground(selected ? list.getSelectionForeground() : list.getForeground());
        setFont(list.getFont());
        if (value instanceof Icon) { setIcon((Icon) value); setText(""); }
        else setText(value == null ? "" : value.toString());
        return this;
    }
}
