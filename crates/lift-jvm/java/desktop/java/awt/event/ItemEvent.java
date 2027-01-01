package java.awt.event;
public class ItemEvent extends java.util.EventObject {
    public static final int SELECTED = 1, DESELECTED = 2;
    private final int state;
    public ItemEvent(Object source, int state) { super(source); this.state = state; }
    public int getStateChange() { return state; }
    public Object getItem() { return getSource(); }
}
