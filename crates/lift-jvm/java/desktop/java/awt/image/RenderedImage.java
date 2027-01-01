package java.awt.image;
public interface RenderedImage {
    int getWidth();
    int getHeight();
    int getRGB(int x, int y);
    boolean hasAlpha();
}
