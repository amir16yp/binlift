package java.awt.image;
import java.awt.Graphics;
public abstract class BufferStrategy {
    public abstract Graphics getDrawGraphics();
    public abstract void show();
    public boolean contentsLost() { return false; }
    public boolean contentsRestored() { return false; }
    public void dispose() {}
}
