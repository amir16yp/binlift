package javax.swing;
public class JRadioButtonMenuItem extends JMenuItem {
    public JRadioButtonMenuItem(String t) { super(t); }
    public JRadioButtonMenuItem(String t, boolean on) { super(t); selected = on; }
    void toggle() { setSelected(true); }
}
