package javax.swing;
import java.awt.*;
/** What does not fit is scrolled up and down by the wheel. */
public class JScrollPane extends JComponent {
    private Component view, header;
    private int offset;
    public JScrollPane() {}
    public JScrollPane(Component c) { setViewportView(c); }
    public JScrollPane(Component c, int vertical, int horizontal) { this(c); }
    public void setViewportView(Component c) {
        removeAll();
        view = c;
        header = c instanceof JTable ? ((JTable) c).getTableHeader() : null;
        if (c != null) add(c);
        /* After the view, so that it is drawn over it. */
        if (header != null) add(header);
    }
    public void setVerticalScrollBarPolicy(int p) {}
    public void setHorizontalScrollBarPolicy(int p) {}
    private int top() { return header == null ? 0 : header.getPreferredSize().height; }
    public Dimension getPreferredSize() {
        if (isPreferredSizeSet() || view == null) return super.getPreferredSize();
        Dimension d = view.getPreferredSize();
        return new Dimension(d.width, d.height + top());
    }
    public void doLayout() { arrange(); }
    protected void arrange() {
        if (view == null) return;
        int top = top(), room = getHeight() - top;
        int h = view instanceof JTextArea ? room : Math.max(room, view.getPreferredSize().height);
        offset = Math.max(0, Math.min(offset, h - room));
        view.setBounds(0, top - offset, getWidth(), h);
        if (header != null) header.setBounds(0, 0, getWidth(), top);
    }
    /** Scroll until this stretch of the view shows. */
    public void reveal(int y, int h) {
        int room = getHeight() - top();
        if (room <= 0) return;
        if (y < offset) offset = y;
        else if (y + h > offset + room) offset = y + h - room;
        arrange();
        repaint();
    }
    protected boolean wheel(int turns) { offset += turns * 16; arrange(); repaint(); return true; }
}
