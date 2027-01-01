package java.awt.geom;
public abstract class Ellipse2D implements java.awt.Shape {
    public abstract double getX();
    public abstract double getY();
    public abstract double getWidth();
    public abstract double getHeight();
    public float[][] outlines() {
        double rx = getWidth() / 2, ry = getHeight() / 2, cx = getX() + rx, cy = getY() + ry;
        int n = Math.min(120, 8 + (int) (Math.max(rx, ry)));
        float[] p = new float[n * 2];
        for (int i = 0; i < n; i++) {
            p[i * 2] = (float) (cx + rx * Math.cos(2 * Math.PI * i / n));
            p[i * 2 + 1] = (float) (cy + ry * Math.sin(2 * Math.PI * i / n));
        }
        return new float[][] {p};
    }
    public double getCenterX() { return getX() + getWidth() / 2; }
    public double getCenterY() { return getY() + getHeight() / 2; }
    public static class Double extends Ellipse2D {
        public double x, y, width, height;
        public Double() {}
        public Double(double x, double y, double width, double height) { this.x = x; this.y = y; this.width = width; this.height = height; }
        public double getX() { return x; }
        public double getY() { return y; }
        public double getWidth() { return width; }
        public double getHeight() { return height; }
    }
    public static class Float extends Ellipse2D {
        public float x, y, width, height;
        public Float() {}
        public Float(float x, float y, float width, float height) { this.x = x; this.y = y; this.width = width; this.height = height; }
        public double getX() { return x; }
        public double getY() { return y; }
        public double getWidth() { return width; }
        public double getHeight() { return height; }
    }
}
