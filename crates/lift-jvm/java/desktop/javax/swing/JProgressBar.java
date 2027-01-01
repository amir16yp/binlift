package javax.swing;
import java.awt.*;
public class JProgressBar extends JComponent {
    private int min, max = 100, value;
    private boolean painted;
    public JProgressBar() {}
    public JProgressBar(int min, int max) { this.min = min; this.max = max; value = min; }
    public void setValue(int v) { value = v; repaint(); }
    public int getValue() { return value; }
    public void setMaximum(int v) { max = v; repaint(); }
    public void setMinimum(int v) { min = v; repaint(); }
    public int getMaximum() { return max; }
    public void setStringPainted(boolean b) { painted = b; }
    public void setIndeterminate(boolean b) {}
    public Dimension getPreferredSize() { return isPreferredSizeSet() ? super.getPreferredSize() : new Dimension(146, 18); }
    protected void paintComponent(Graphics g) {
        float t = max > min ? Math.max(0, Math.min(1, (value - min) / (float) (max - min))) : 0;
        g.setColor(Color.white);
        g.fillRect(0, 0, getWidth(), getHeight());
        g.setColor(new Color(90, 150, 235));
        g.fillRect(0, 0, (int) (t * getWidth()), getHeight());
        g.setColor(Color.gray);
        g.drawRect(0, 0, getWidth() - 1, getHeight() - 1);
        if (painted) {
            String s = Math.round(t * 100) + "%";
            g.setColor(Color.black);
            g.drawString(s, (getWidth() - g.getFontMetrics().stringWidth(s)) / 2, getHeight() / 2 + 4);
        }
    }
}
