package javax.swing;
import java.awt.*;
import javax.swing.border.*;
public class BorderFactory {
    public static Border createEmptyBorder() { return createEmptyBorder(0, 0, 0, 0); }
    public static Border createEmptyBorder(int t, int l, int b, int r) { return new Lines(new Insets(t, l, b, r), null, 0, null); }
    public static Border createLineBorder(Color c) { return createLineBorder(c, 1); }
    public static Border createLineBorder(Color c, int n) { return new Lines(new Insets(n, n, n, n), c, n, null); }
    public static Border createEtchedBorder() { return createLineBorder(Color.lightGray); }
    public static Border createLoweredBevelBorder() { return createLineBorder(Color.gray); }
    public static Border createRaisedBevelBorder() { return createLineBorder(Color.gray); }
    public static TitledBorder createTitledBorder(String t) { return new TitledBorder(t); }
    public static TitledBorder createTitledBorder(Border around, String t) { return new TitledBorder(t); }
}
