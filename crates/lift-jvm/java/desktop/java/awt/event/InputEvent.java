package java.awt.event;
public class InputEvent extends java.util.EventObject {
    public static final int SHIFT_MASK = 1, CTRL_MASK = 2, META_MASK = 4, ALT_MASK = 8;
    public static final int SHIFT_DOWN_MASK = 64, CTRL_DOWN_MASK = 128, META_DOWN_MASK = 256, ALT_DOWN_MASK = 512, BUTTON1_DOWN_MASK = 1024;
    /** What is held down now, as the host says: 1 shift, 2 control, 4 alt, 8 command. */
    public static int held;
    private final long when;
    private final int keys = held;
    InputEvent(Object source, long when) { super(source); this.when = when; }
    public boolean isShiftDown() { return (keys & 1) != 0; }
    public boolean isControlDown() { return (keys & 2) != 0; }
    public boolean isAltDown() { return (keys & 4) != 0; }
    public boolean isMetaDown() { return (keys & 8) != 0; }
    public int getModifiersEx() { return (isShiftDown() ? SHIFT_DOWN_MASK : 0) | (isControlDown() ? CTRL_DOWN_MASK : 0) | (isAltDown() ? ALT_DOWN_MASK : 0) | (isMetaDown() ? META_DOWN_MASK : 0); }
    public int getModifiers() { return (keys & 3) | (isMetaDown() ? META_MASK : 0) | (isAltDown() ? ALT_MASK : 0); }
    public long getWhen() { return when; }
}
