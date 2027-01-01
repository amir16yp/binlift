package javax.swing;
public class JCheckBoxMenuItem extends JMenuItem {
    public JCheckBoxMenuItem(String t) { super(t); }
    public JCheckBoxMenuItem(String t, boolean on) { super(t); selected = on; }
    void toggle() { setSelected(!selected); }
}
