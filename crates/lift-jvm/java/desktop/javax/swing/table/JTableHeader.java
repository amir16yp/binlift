package javax.swing.table;
import java.awt.*;
import javax.swing.*;
/** The names of a table's columns; a click sorts by one, if the table sorts. */
public class JTableHeader extends JComponent {
    private final JTable table;
    public JTableHeader(JTable table) { this.table = table; }
    public void setReorderingAllowed(boolean b) {}
    public void setResizingAllowed(boolean b) {}
    public Dimension getPreferredSize() { return new Dimension(table.getPreferredSize().width, used().getSize() + 10); }
    protected void grabbed(int x, int y, int clicks) { table.sortAt(x); }
    protected void paintComponent(Graphics g) {
        g.setColor(new Color(238, 238, 238));
        g.fillRect(0, 0, getWidth(), getHeight());
        FontMetrics m = g.getFontMetrics(used());
        g.setFont(used());
        int x = 0, y = (getHeight() + m.getAscent() - m.getDescent()) / 2;
        for (int c = 0; c < table.getColumnCount(); c++) {
            int w = table.columnWidth(c);
            Graphics cell = g.create(x, 0, w, getHeight());
            cell.setColor(Color.black);
            cell.setFont(used());
            cell.drawString(table.getColumnName(c) + table.sortMark(c), 5, y);
            cell.dispose();
            g.setColor(Color.gray);
            g.drawLine(x + w - 1, 2, x + w - 1, getHeight() - 3);
            x += w;
        }
        g.setColor(Color.gray);
        g.drawLine(0, getHeight() - 1, getWidth(), getHeight() - 1);
    }
}
