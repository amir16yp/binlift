package java.awt;
public class BasicStroke implements Stroke {
    final float width;
    public BasicStroke() { width = 1; }
    public BasicStroke(float w) { width = w; }
    public float getLineWidth() { return width; }
}
