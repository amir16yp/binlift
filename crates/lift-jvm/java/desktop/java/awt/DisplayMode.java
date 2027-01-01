package java.awt;
public final class DisplayMode {
    private final int width, height, depth, rate;
    public DisplayMode(int width, int height, int bitDepth, int refreshRate) { this.width = width; this.height = height; depth = bitDepth; rate = refreshRate; }
    public int getWidth() { return width; }
    public int getHeight() { return height; }
    public int getBitDepth() { return depth; }
    public int getRefreshRate() { return rate; }
}
