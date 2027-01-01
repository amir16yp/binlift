package java.awt;
/** The program paints into the window's triangles, and shows them when it likes. */
final class Strategy extends java.awt.image.BufferStrategy {
    private final Component of;
    Strategy(Component c) { of = c; }
    public Graphics getDrawGraphics() { Toolkit.active = true; return of.screen(); }
    public void show() { Toolkit.show(); }
}
