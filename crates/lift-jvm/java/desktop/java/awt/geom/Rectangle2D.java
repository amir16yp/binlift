package java.awt.geom;
public abstract class Rectangle2D implements java.awt.Shape {
    public abstract double getX();
    public abstract double getY();
    public abstract double getWidth();
    public abstract double getHeight();
    public float[][] outlines() {
        float l = (float) getX(), t = (float) getY(), r = l + (float) getWidth(), b = t + (float) getHeight();
        return new float[][] {{l, t, r, t, r, b, l, b}};
    }
    public double getMinX() { return getX(); }
    public double getMinY() { return getY(); }
    public double getMaxX() { return getX() + getWidth(); }
    public double getMaxY() { return getY() + getHeight(); }
    public double getCenterX() { return getX() + getWidth() / 2; }
    public double getCenterY() { return getY() + getHeight() / 2; }
    public static class Double extends Rectangle2D {
        public double x, y, width, height;
        public Double() {}
        public Double(double x, double y, double width, double height) { this.x = x; this.y = y; this.width = width; this.height = height; }
        public double getX() { return x; }
        public double getY() { return y; }
        public double getWidth() { return width; }
        public double getHeight() { return height; }
    }
    public static class Float extends Rectangle2D {
        public float x, y, width, height;
        public Float() {}
        public Float(float x, float y, float width, float height) { this.x = x; this.y = y; this.width = width; this.height = height; }
        public double getX() { return x; }
        public double getY() { return y; }
        public double getWidth() { return width; }
        public double getHeight() { return height; }
    }
}
