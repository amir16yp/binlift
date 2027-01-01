package javax.swing.border;
import java.awt.*;
public class TitledBorder extends Lines {
    public TitledBorder(String title) { super(new Insets(18, 6, 6, 6), Color.lightGray, 1, title); }
    public TitledBorder(Border around, String title) { this(title); }
}
