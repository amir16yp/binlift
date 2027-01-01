package javax.swing;
public class ButtonGroup {
    private final java.util.ArrayList<AbstractButton> all = new java.util.ArrayList<>();
    public void add(AbstractButton b) { all.add(b); b.group = this; }
    void chose(AbstractButton chosen) { for (AbstractButton b : all) if (b != chosen) b.setSelected(false); }
}
