package java.awt.geom;
public abstract class RoundRectangle2D implements java.awt.Shape {
    public abstract double getX();
    public abstract double getY();
    public abstract double getWidth();
    public abstract double getHeight();
    public abstract double getArcWidth();
    public abstract double getArcHeight();
    public float[][] outlines() {
        double rx = Math.min(getArcWidth(), getWidth()) / 2, ry = Math.min(getArcHeight(), getHeight()) / 2;
        float[] p = new float[4 * 9 * 2];
        int at = 0;
        for (int c = 0; c < 4; c++) {
            double cx = c == 0 || c == 3 ? getX() + getWidth() - rx : getX() + rx, cy = c < 2 ? getY() + getHeight() - ry : getY() + ry;
            for (int i = 0; i <= 8; i++) {
                double a = (c + i / 8.0) * Math.PI / 2;
                p[at++] = (float) (cx + rx * Math.cos(a));
                p[at++] = (float) (cy + ry * Math.sin(a));
            }
        }
        return new float[][] {p};
    }
    public static class Double extends RoundRectangle2D {
        public double x, y, width, height, arcWidth, arcHeight;
        public Double() {}
        public Double(double x, double y, double width, double height, double arcWidth, double arcHeight) { this.x = x; this.y = y; this.width = width; this.height = height; this.arcWidth = arcWidth; this.arcHeight = arcHeight; }
        public double getX() { return x; }
        public double getY() { return y; }
        public double getWidth() { return width; }
        public double getHeight() { return height; }
        public double getArcWidth() { return arcWidth; }
        public double getArcHeight() { return arcHeight; }
    }
    public static class Float extends RoundRectangle2D {
        public float x, y, width, height, arcWidth, arcHeight;
        public Float() {}
        public Float(float x, float y, float width, float height, float arcWidth, float arcHeight) { this.x = x; this.y = y; this.width = width; this.height = height; this.arcWidth = arcWidth; this.arcHeight = arcHeight; }
        public double getX() { return x; }
        public double getY() { return y; }
        public double getWidth() { return width; }
        public double getHeight() { return height; }
        public double getArcWidth() { return arcWidth; }
        public double getArcHeight() { return arcHeight; }
    }
}
