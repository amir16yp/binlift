package java.awt.image;
public class WritableRaster {
    private final BufferedImage of;
    WritableRaster(BufferedImage b) { of = b; }
    public DataBuffer getDataBuffer() { return new DataBufferInt(of.data); }
    public int getWidth() { return of.getWidth(); }
    public int getHeight() { return of.getHeight(); }
}
