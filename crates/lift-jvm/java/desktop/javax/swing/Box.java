package javax.swing;
import java.awt.*;
public class Box extends JComponent {
    public Box(int axis) { setLayout(new BoxLayout(this, axis)); setOpaque(false); }
    public static Box createHorizontalBox() { return new Box(0); }
    public static Box createVerticalBox() { return new Box(1); }
    private static Component space(int w, int h) { Box b = new Box(0); b.setPreferredSize(new Dimension(w, h)); return b; }
    public static Component createRigidArea(Dimension d) { return space(d.width, d.height); }
    public static Component createHorizontalStrut(int w) { return space(w, 0); }
    public static Component createVerticalStrut(int h) { return space(0, h); }
    public static Component createHorizontalGlue() { return space(0, 0); }
    public static Component createVerticalGlue() { return space(0, 0); }
    public static Component createGlue() { return space(0, 0); }
}
