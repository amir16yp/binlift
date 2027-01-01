package java.awt;
import java.awt.image.BufferedImage;
import java.awt.image.ImageObserver;
public abstract class Image {
    public static final int SCALE_DEFAULT = 1, SCALE_FAST = 2, SCALE_SMOOTH = 4, SCALE_REPLICATE = 8, SCALE_AREA_AVERAGING = 16;
    public abstract BufferedImage pixels();
    public int getWidth(ImageObserver o) { return pixels().getWidth(); }
    public int getHeight(ImageObserver o) { return pixels().getHeight(); }
    public abstract Graphics getGraphics();
    public void flush() {}
    public Image getScaledInstance(int w, int h, int hints) {
        BufferedImage from = pixels();
        if (w < 0) w = from.getWidth() * h / from.getHeight();
        if (h < 0) h = from.getHeight() * w / from.getWidth();
        return from.scaled(w, h);
    }
}
