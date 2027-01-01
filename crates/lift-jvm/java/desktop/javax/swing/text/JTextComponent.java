package javax.swing.text;
import java.awt.*;
import java.awt.datatransfer.*;
import java.awt.event.*;
import javax.swing.*;
/** Text with a place to type, and a selection from `mark` to there. */
public class JTextComponent extends JComponent {
    protected final StringBuilder text = new StringBuilder();
    protected int caret;
    private int mark;
    private boolean editable = true;
    protected final java.util.ArrayList<ActionListener> actions = new java.util.ArrayList<>();
    public JTextComponent() { setFocusable(true); }
    public String getText() { return text.toString(); }
    public void setText(String t) { text.setLength(0); if (t != null) text.append(t); caret = mark = text.length(); repaint(); }
    public void setEditable(boolean e) { editable = e; repaint(); }
    public boolean isEditable() { return editable; }
    private int inside(int p) { return Math.max(0, Math.min(p, text.length())); }
    public void setCaretPosition(int p) { caret = mark = inside(p); moved(); }
    public void moveCaretPosition(int p) { caret = inside(p); moved(); }
    public int getCaretPosition() { return caret; }
    public int getSelectionStart() { return Math.min(inside(mark), inside(caret)); }
    public int getSelectionEnd() { return Math.max(inside(mark), inside(caret)); }
    public String getSelectedText() { return getSelectionStart() == getSelectionEnd() ? null : text.substring(getSelectionStart(), getSelectionEnd()); }
    public void select(int from, int to) { mark = inside(from); caret = Math.max(mark, inside(to)); moved(); }
    public void setSelectionStart(int p) { select(p, Math.max(p, getSelectionEnd())); }
    public void setSelectionEnd(int p) { select(Math.min(p, getSelectionStart()), p); }
    public void selectAll() { mark = 0; caret = text.length(); moved(); }
    public void replaceSelection(String s) {
        int from = getSelectionStart();
        text.delete(from, getSelectionEnd());
        if (s != null) text.insert(from, s);
        caret = mark = from + (s == null ? 0 : s.length());
        moved();
    }
    public void copy() {
        String s = getSelectedText();
        if (s != null && !secret()) Toolkit.getDefaultToolkit().getSystemClipboard().setContents(new StringSelection(s), null);
    }
    public void cut() { if (editable && !secret()) { copy(); replaceSelection(""); } }
    public void paste() {
        if (!editable) return;
        try {
            Object s = Toolkit.getDefaultToolkit().getSystemClipboard().getData(DataFlavor.stringFlavor);
            replaceSelection(allowed((String) s));
        } catch (UnsupportedFlavorException | java.io.IOException e) {}
    }
    protected boolean secret() { return false; }
    protected String allowed(String s) { return s; }
    protected void enter() {}
    protected void moved() { repaint(); }
    /** The place in the text nearest to a point, and the one a line away. */
    protected int index(int x, int y) { return caret; }
    protected int line(int from, int by) { return from; }

    protected void grabbed(int x, int y, int clicks) {
        int at = index(x, y);
        if (clicks > 1) {
            int from = at, to = at;
            if (clicks == 2) {
                while (from > 0 && word(text.charAt(from - 1))) from--;
                while (to < text.length() && word(text.charAt(to))) to++;
            } else {
                while (from > 0 && text.charAt(from - 1) != '\n') from--;
                while (to < text.length() && text.charAt(to) != '\n') to++;
            }
            select(from, to);
        } else if ((InputEvent.held & 1) != 0) moveCaretPosition(at);
        else setCaretPosition(at);
    }
    protected void held(int x, int y) { moveCaretPosition(index(x, y)); }
    private static boolean word(char c) { return Character.isLetterOrDigit(c) || c == '_'; }

    private void go(int to) {
        if ((InputEvent.held & 1) != 0) moveCaretPosition(to);
        else setCaretPosition(to);
    }
    protected void keyed(int code, char c) {
        boolean command = (InputEvent.held & 10) != 0, some = getSelectionStart() != getSelectionEnd();
        boolean shift = (InputEvent.held & 1) != 0;
        if (command) {
            if (code == KeyEvent.VK_A) selectAll();
            else if (code == KeyEvent.VK_C) copy();
            else if (code == KeyEvent.VK_X) cut();
            else if (code == KeyEvent.VK_V) paste();
            else if (code == KeyEvent.VK_LEFT) go(line(caret, Integer.MIN_VALUE));
            else if (code == KeyEvent.VK_RIGHT) go(line(caret, Integer.MAX_VALUE));
            return;
        }
        if (code == KeyEvent.VK_LEFT) go(some && !shift ? getSelectionStart() : caret - 1);
        else if (code == KeyEvent.VK_RIGHT) go(some && !shift ? getSelectionEnd() : caret + 1);
        else if (code == KeyEvent.VK_UP) go(line(caret, -1));
        else if (code == KeyEvent.VK_DOWN) go(line(caret, 1));
        else if (code == KeyEvent.VK_HOME) go(line(caret, Integer.MIN_VALUE));
        else if (code == KeyEvent.VK_END) go(line(caret, Integer.MAX_VALUE));
        else if (!editable) return;
        else if (c == 8 || code == KeyEvent.VK_DELETE) {
            if (!some) moveCaretPosition(c == 8 ? caret - 1 : caret + 1);
            replaceSelection("");
        }
        else if (c == 10) enter();
        else if (c != 0xffff && c >= ' ') replaceSelection(String.valueOf(c));
        repaint();
    }
    protected void field(Graphics g) {
        g.setColor(editable && isEnabled() ? Color.white : new Color(238, 238, 238));
        g.fillRect(0, 0, getWidth(), getHeight());
        g.setColor(hasFocus() ? new Color(80, 130, 230) : Color.gray);
        g.drawRect(0, 0, getWidth() - 1, getHeight() - 1);
        g.setColor(isEnabled() ? Color.black : Color.gray);
    }
    protected void highlight(Graphics g, int x, int y, int w, int h) {
        Color was = g.getColor();
        g.setColor(new Color(184, 207, 229));
        g.fillRect(x, y, w, h);
        g.setColor(was);
    }
}
