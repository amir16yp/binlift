package javax.swing.border;
import java.awt.*;
public interface Border {
    void paintBorder(Component c, Graphics g, int x, int y, int w, int h);
    default Insets getBorderInsets(Component c) { return new Insets(0, 0, 0, 0); }
}
