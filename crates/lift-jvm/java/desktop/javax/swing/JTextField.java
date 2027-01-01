package javax.swing;
import java.awt.*;
import java.awt.event.*;
public class JTextField extends javax.swing.text.JTextComponent {
    private int columns, scroll;
    public JTextField() {}
    public JTextField(int columns) { this.columns = columns; }
    public JTextField(String t) { setText(t); }
    public JTextField(String t, int columns) { this.columns = columns; setText(t); }
    public void addActionListener(ActionListener l) { actions.add(l); }
    protected void enter() { for (ActionListener l : actions) l.actionPerformed(new ActionEvent(this, 1001, getText())); }
    public void setHorizontalAlignment(int a) {}
    public void setColumns(int c) { columns = c; }
    public Dimension getPreferredSize() {
        if (isPreferredSizeSet()) return super.getPreferredSize();
        return new Dimension(columns > 0 ? columns * widthOf("m") + 10 : Math.max(60, widthOf(getText()) + 12), used().getSize() + 12);
    }
    /** What is on the screen for the text. */
    String shown() { return getText(); }
    protected String allowed(String s) { return s.replace('\n', ' '); }
    protected int line(int from, int by) { return by < 0 ? 0 : text.length(); }
    protected int index(int x, int y) {
        String s = shown();
        int at = 0;
        while (at < s.length() && 5 - scroll + widthOf(s.substring(0, at)) + widthOf(s.substring(at, at + 1)) / 2 < x) at++;
        return at;
    }
    protected void paintComponent(Graphics g) {
        field(g);
        FontMetrics m = g.getFontMetrics();
        String s = shown();
        int y = (getHeight() + m.getAscent() - m.getDescent()) / 2, before = m.stringWidth(s.substring(0, caret));
        scroll = Math.max(0, before - getWidth() + 10);
        int from = getSelectionStart(), to = getSelectionEnd();
        if (hasFocus() && from < to)
            highlight(g, 5 - scroll + m.stringWidth(s.substring(0, from)), y - m.getAscent(), m.stringWidth(s.substring(from, to)), m.getHeight());
        g.drawString(s, 5 - scroll, y);
        if (hasFocus()) g.fillRect(5 - scroll + before, y - m.getAscent(), 1, m.getHeight() - 2);
    }
}
