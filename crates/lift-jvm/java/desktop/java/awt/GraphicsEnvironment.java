package java.awt;
public abstract class GraphicsEnvironment {
    private static final GraphicsDevice SCREEN = new GraphicsDevice() {};
    private static final GraphicsEnvironment LOCAL = new GraphicsEnvironment() {};
    public static GraphicsEnvironment getLocalGraphicsEnvironment() { return LOCAL; }
    public static boolean isHeadless() { return false; }
    public GraphicsDevice getDefaultScreenDevice() { return SCREEN; }
    public GraphicsDevice[] getScreenDevices() { return new GraphicsDevice[] {SCREEN}; }
}
