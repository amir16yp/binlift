package javax.swing;
public class SwingUtilities {
    public static void invokeLater(Runnable r) { java.awt.Toolkit.invokeLater(r); }
    public static void invokeAndWait(Runnable r) throws InterruptedException { java.awt.Toolkit.invokeAndWait(r); }
    public static boolean isEventDispatchThread() { return java.awt.Toolkit.isEventThread(); }
    public static boolean isLeftMouseButton(java.awt.event.MouseEvent e) { return e.getButton() == 1; }
    public static boolean isRightMouseButton(java.awt.event.MouseEvent e) { return e.getButton() == 3; }
    public static java.awt.Window getWindowAncestor(java.awt.Component c) {
        for (java.awt.Container p = c.getParent(); p != null; p = p.getParent()) if (p instanceof java.awt.Window) return (java.awt.Window) p;
        return null;
    }
}
