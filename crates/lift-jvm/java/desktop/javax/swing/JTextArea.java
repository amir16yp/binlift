package javax.swing;
import java.awt.*;
public class JTextArea extends javax.swing.text.JTextComponent {
    private int rows, columns, first;
    public JTextArea() {}
    public JTextArea(String t) { setText(t); }
    public JTextArea(int rows, int columns) { this.rows = rows; this.columns = columns; }
    public JTextArea(String t, int rows, int columns) { this(rows, columns); setText(t); }
    public void append(String s) {
        text.append(s);
        setCaretPosition(text.length());
        /* Keep the end in sight. */
        first = Math.max(0, count() - visible());
        repaint();
    }
    public void insert(String s, int at) { text.insert(at, s); if (caret >= at) setCaretPosition(caret + s.length()); repaint(); }
    public void replaceRange(String s, int from, int to) { select(from, to); replaceSelection(s); }
    public void setLineWrap(boolean w) {}
    public void setWrapStyleWord(boolean w) {}
    public int getLineCount() { return count(); }
    private int count() { int n = 1; for (int i = 0; i < text.length(); i++) if (text.charAt(i) == '\n') n++; return n; }
    private int pitch() { return getFontMetrics(used()).getHeight(); }
    private int visible() { return Math.max(1, (getHeight() - 6) / pitch()); }
    protected void enter() { replaceSelection("\n"); }
    protected boolean wheel(int turns) { first = Math.max(0, Math.min(first + turns, count() - visible())); repaint(); return true; }
    public Dimension getPreferredSize() {
        if (isPreferredSizeSet()) return super.getPreferredSize();
        int w = columns > 0 ? columns * widthOf("m") + 10 : 200;
        int h = (rows > 0 ? rows : count()) * (used().getSize() + 4) + 8;
        return new Dimension(w, h);
    }
    private String[] lines() { return getText().split("\n", -1); }
    protected int index(int x, int y) {
        String[] lines = lines();
        int row = Math.max(0, Math.min(lines.length - 1, first + Math.floorDiv(y - 4, pitch()))), at = 0;
        for (int i = 0; i < row; i++) at += lines[i].length() + 1;
        String s = lines[row];
        int in = 0;
        while (in < s.length() && 5 + widthOf(s.substring(0, in)) + widthOf(s.substring(in, in + 1)) / 2 < x) in++;
        return at + in;
    }
    protected int line(int from, int by) {
        String[] lines = lines();
        int row = 0, at = 0;
        while (row < lines.length - 1 && from > at + lines[row].length()) at += lines[row++].length() + 1;
        if (by == Integer.MIN_VALUE) return at;
        if (by == Integer.MAX_VALUE) return at + lines[row].length();
        int column = from - at, to = row + by;
        if (to < 0) return 0;
        if (to >= lines.length) return text.length();
        int start = 0;
        for (int i = 0; i < to; i++) start += lines[i].length() + 1;
        return start + Math.min(column, lines[to].length());
    }
    protected void moved() {
        if (getHeight() > 0) {
            int row = 0;
            for (int i = 0; i < caret && i < text.length(); i++) if (text.charAt(i) == '\n') row++;
            if (row < first) first = row;
            if (row >= first + visible()) first = row - visible() + 1;
        }
        repaint();
    }
    protected void paintComponent(Graphics g) {
        field(g);
        FontMetrics m = g.getFontMetrics();
        String[] lines = lines();
        int at = 0, from = getSelectionStart(), to = getSelectionEnd();
        for (int i = 0; i < lines.length; i++) {
            int y = 4 + (i - first) * m.getHeight() + m.getAscent(), end = at + lines[i].length();
            if (i >= first) {
                if (hasFocus() && from < to && from <= end && to > at) {
                    int a = Math.max(from, at) - at, b = Math.min(to, end) - at;
                    int x = 5 + m.stringWidth(lines[i].substring(0, a));
                    highlight(g, x, y - m.getAscent(), m.stringWidth(lines[i].substring(a, b)) + (to > end ? 6 : 0), m.getHeight());
                }
                g.drawString(lines[i], 5, y);
                if (hasFocus() && isEditable() && caret >= at && caret <= end)
                    g.fillRect(5 + m.stringWidth(lines[i].substring(0, caret - at)), y - m.getAscent(), 1, m.getHeight() - 2);
            }
            at = end + 1;
        }
    }
}
