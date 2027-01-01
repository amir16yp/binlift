package javax.swing;
import java.awt.*;
import javax.swing.event.*;
public class JSlider extends JComponent implements SwingConstants {
    private int min, max, value, orientation = HORIZONTAL;
    private final java.util.ArrayList<ChangeListener> changes = new java.util.ArrayList<>();
    public JSlider() { this(HORIZONTAL, 0, 100, 50); }
    public JSlider(int min, int max) { this(HORIZONTAL, min, max, (min + max) / 2); }
    public JSlider(int min, int max, int value) { this(HORIZONTAL, min, max, value); }
    public JSlider(int orientation, int min, int max, int value) { this.orientation = orientation; this.min = min; this.max = max; this.value = value; }
    public int getValue() { return value; }
    public void setValue(int v) {
        v = Math.max(min, Math.min(max, v));
        if (v == value) return;
        value = v;
        for (ChangeListener l : changes) l.stateChanged(new ChangeEvent(this));
        repaint();
    }
    public int getMinimum() { return min; }
    public int getMaximum() { return max; }
    public void setMinimum(int v) { min = v; repaint(); }
    public void setMaximum(int v) { max = v; repaint(); }
    public boolean getValueIsAdjusting() { return false; }
    public void addChangeListener(ChangeListener l) { changes.add(l); }
    public void setMajorTickSpacing(int n) {}
    public void setMinorTickSpacing(int n) {}
    public void setPaintTicks(boolean b) {}
    public void setPaintLabels(boolean b) {}
    public Dimension getPreferredSize() {
        if (isPreferredSizeSet()) return super.getPreferredSize();
        return orientation == HORIZONTAL ? new Dimension(200, 24) : new Dimension(24, 200);
    }
    protected void held(int x, int y) {
        float t = orientation == HORIZONTAL ? (x - 8f) / (getWidth() - 16) : 1 - (y - 8f) / (getHeight() - 16);
        setValue(min + Math.round(Math.max(0, Math.min(1, t)) * (max - min)));
    }
    protected void paintComponent(Graphics g) {
        float t = max > min ? (value - min) / (float) (max - min) : 0;
        g.setColor(Color.lightGray);
        int x, y;
        if (orientation == HORIZONTAL) {
            g.fillRect(8, getHeight() / 2 - 2, getWidth() - 16, 4);
            x = 8 + (int) (t * (getWidth() - 16));
            y = getHeight() / 2;
        } else {
            g.fillRect(getWidth() / 2 - 2, 8, 4, getHeight() - 16);
            x = getWidth() / 2;
            y = 8 + (int) ((1 - t) * (getHeight() - 16));
        }
        g.setColor(Color.white);
        g.fillOval(x - 7, y - 7, 14, 14);
        g.setColor(Color.gray);
        g.drawOval(x - 7, y - 7, 13, 13);
    }
}
