package java.awt;
public abstract class GraphicsDevice {
    public DisplayMode getDisplayMode() {
        Dimension d = Toolkit.getDefaultToolkit().getScreenSize();
        return new DisplayMode(d.width, d.height, 32, 60);
    }
}
