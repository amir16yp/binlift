package javax.swing;
import java.awt.*;
import java.awt.image.BufferedImage;
public class ImageIcon implements Icon {
    private Image image;
    public ImageIcon() {}
    public ImageIcon(Image i) { image = i; }
    public ImageIcon(String path) { image = Toolkit.getDefaultToolkit().getImage(path); }
    public ImageIcon(java.net.URL u) { image = Toolkit.getDefaultToolkit().getImage(u); }
    public ImageIcon(byte[] b) { image = BufferedImage.decoded(b); }
    public Image getImage() { return image; }
    public void setImage(Image i) { image = i; }
    public int getIconWidth() { return image == null ? -1 : image.getWidth(null); }
    public int getIconHeight() { return image == null ? -1 : image.getHeight(null); }
    public void paintIcon(Component c, Graphics g, int x, int y) { if (image != null) g.drawImage(image, x, y, null); }
}
