package javax.swing;
import java.awt.*;
public class JLabel extends JComponent implements SwingConstants {
    private String text;
    private Icon icon;
    private int align = LEFT;
    public JLabel() { this("", null, LEFT); }
    public JLabel(String t) { this(t, null, LEFT); }
    public JLabel(String t, int align) { this(t, null, align); }
    public JLabel(Icon i) { this("", i, CENTER); }
    public JLabel(Icon i, int align) { this("", i, align); }
    public JLabel(String t, Icon i, int align) { text = t == null ? "" : t; icon = i; this.align = align; setOpaque(false); }
    public void setText(String t) { text = t == null ? "" : t; repaint(); }
    public String getText() { return text; }
    public void setIcon(Icon i) { icon = i; repaint(); }
    public Icon getIcon() { return icon; }
    public void setHorizontalAlignment(int a) { align = a; repaint(); }
    public void setVerticalAlignment(int a) {}
    private String[] lines() { return text.startsWith("<html>") ? text.replaceAll("(?i)<br\\s*/?>", "\n").replaceAll("<[^>]*>", "").split("\n") : new String[] {text}; }
    public Dimension getPreferredSize() {
        if (isPreferredSizeSet()) return super.getPreferredSize();
        String[] lines = lines();
        int w = 0;
        for (String l : lines) w = Math.max(w, widthOf(l));
        int h = (used().getSize() + 4) * lines.length + 4;
        if (icon != null) { w += icon.getIconWidth() + (text.isEmpty() ? 0 : 4); h = Math.max(h, icon.getIconHeight()); }
        Insets in = getInsets();
        return new Dimension(w + in.left + in.right + (icon != null ? 0 : 4), h + in.top + in.bottom);
    }
    protected void paintComponent(Graphics g) {
        FontMetrics m = g.getFontMetrics();
        String[] lines = lines();
        int y = (getHeight() - m.getHeight() * lines.length) / 2;
        int iconWidth = icon != null ? icon.getIconWidth() + (text.isEmpty() ? 0 : 4) : 0;
        for (int i = 0; i < lines.length; i++) {
            int w = m.stringWidth(lines[i]) + iconWidth;
            int x = align == CENTER ? (getWidth() - w) / 2 : align == RIGHT || align == TRAILING ? getWidth() - w - 2 : getInsets().left + 2;
            if (i == 0 && icon != null) icon.paintIcon(this, g, x, (getHeight() - icon.getIconHeight()) / 2);
            g.drawString(lines[i], x + iconWidth, y + i * m.getHeight() + m.getAscent());
        }
    }
}
