package java.awt;
public final class Popups {
    public static void open(Component c) { Toolkit.popup = c; c.validate(); Toolkit.dirty = true; }
    public static void close(Component c) { if (Toolkit.popup == c) { Toolkit.popup = null; Toolkit.dirty = true; } }
    public static void closeAll() { Toolkit.popup = null; Toolkit.dirty = true; }
}
