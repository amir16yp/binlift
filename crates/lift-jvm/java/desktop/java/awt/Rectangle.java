package java.awt;
public class Rectangle implements Shape {
    public int x, y, width, height;
    public Rectangle() {}
    public Rectangle(int x, int y, int w, int h) { this.x = x; this.y = y; width = w; height = h; }
    public Rectangle(int w, int h) { this(0, 0, w, h); }
    public Rectangle(Rectangle r) { this(r.x, r.y, r.width, r.height); }
    public Rectangle(Point p, Dimension d) { this(p.x, p.y, d.width, d.height); }
    public Rectangle(Dimension d) { this(0, 0, d.width, d.height); }
    public boolean contains(int px, int py) { return px >= x && py >= y && px < x + width && py < y + height; }
    public boolean contains(Point p) { return contains(p.x, p.y); }
    public boolean contains(Rectangle r) { return r.x >= x && r.y >= y && r.x + r.width <= x + width && r.y + r.height <= y + height; }
    public boolean intersects(Rectangle r) { return width > 0 && height > 0 && r.width > 0 && r.height > 0 && r.x < x + width && x < r.x + r.width && r.y < y + height && y < r.y + r.height; }
    public Rectangle intersection(Rectangle r) {
        int l = Math.max(x, r.x), t = Math.max(y, r.y);
        return new Rectangle(l, t, Math.min(x + width, r.x + r.width) - l, Math.min(y + height, r.y + r.height) - t);
    }
    public Rectangle union(Rectangle r) {
        int l = Math.min(x, r.x), t = Math.min(y, r.y);
        return new Rectangle(l, t, Math.max(x + width, r.x + r.width) - l, Math.max(y + height, r.y + r.height) - t);
    }
    public boolean isEmpty() { return width <= 0 || height <= 0; }
    public void setBounds(int x, int y, int w, int h) { this.x = x; this.y = y; width = w; height = h; }
    public void setLocation(int x, int y) { this.x = x; this.y = y; }
    public void setSize(int w, int h) { width = w; height = h; }
    public void translate(int dx, int dy) { x += dx; y += dy; }
    public void grow(int h, int v) { x -= h; y -= v; width += 2 * h; height += 2 * v; }
    public Rectangle getBounds() { return new Rectangle(this); }
    public double getX() { return x; }
    public double getY() { return y; }
    public double getWidth() { return width; }
    public double getHeight() { return height; }
    public double getCenterX() { return x + width / 2.0; }
    public double getCenterY() { return y + height / 2.0; }
    public double getMaxX() { return x + width; }
    public double getMaxY() { return y + height; }
    public float[][] outlines() { return new float[][] {{x, y, x + width, y, x + width, y + height, x, y + height}}; }
    public boolean equals(Object o) { return o instanceof Rectangle && ((Rectangle) o).x == x && ((Rectangle) o).y == y && ((Rectangle) o).width == width && ((Rectangle) o).height == height; }
    public int hashCode() { return (x * 31 + y) * 31 * 31 + width * 31 + height; }
    public String toString() { return "java.awt.Rectangle[x=" + x + ",y=" + y + ",width=" + width + ",height=" + height + "]"; }
    public Dimension getSize() { return new Dimension(width, height); }
}
