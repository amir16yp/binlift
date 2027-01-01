package java.awt.geom;
public abstract class Path2D implements java.awt.Shape {
    public static final int WIND_EVEN_ODD = 0, WIND_NON_ZERO = 1;
    private final java.util.ArrayList<float[]> parts = new java.util.ArrayList<>();
    private float[] points = new float[16];
    private int used;
    private boolean shut;
    private void add(double x, double y) {
        if (used == points.length) points = java.util.Arrays.copyOf(points, used * 2);
        points[used++] = (float) x;
        points[used++] = (float) y;
    }
    private void end() {
        if (used > 0) parts.add(java.util.Arrays.copyOf(points, used));
        used = 0;
    }
    public void moveTo(double x, double y) { end(); add(x, y); }
    public void lineTo(double x, double y) {
        if (used == 0 && !parts.isEmpty()) { float[] p = parts.get(parts.size() - 1); add(p[0], p[1]); }
        add(x, y);
    }
    public void quadTo(double cx, double cy, double x, double y) {
        double x0 = points[used - 2], y0 = points[used - 1];
        for (int i = 1; i <= 12; i++) {
            double t = i / 12.0, u = 1 - t;
            add(u * u * x0 + 2 * u * t * cx + t * t * x, u * u * y0 + 2 * u * t * cy + t * t * y);
        }
    }
    public void curveTo(double ax, double ay, double bx, double by, double x, double y) {
        double x0 = points[used - 2], y0 = points[used - 1];
        for (int i = 1; i <= 20; i++) {
            double t = i / 20.0, u = 1 - t;
            add(u * u * u * x0 + 3 * u * u * t * ax + 3 * u * t * t * bx + t * t * t * x,
                u * u * u * y0 + 3 * u * u * t * ay + 3 * u * t * t * by + t * t * t * y);
        }
    }
    public void closePath() { shut = true; end(); }
    public void reset() { parts.clear(); used = 0; }
    public float[][] outlines() {
        int n = parts.size() + (used > 0 ? 1 : 0);
        float[][] out = new float[n][];
        for (int i = 0; i < parts.size(); i++) out[i] = parts.get(i);
        if (used > 0) out[n - 1] = java.util.Arrays.copyOf(points, used);
        return out;
    }
    public boolean closed() { return shut; }
    public static class Double extends Path2D {
        public Double() {}
        public Double(int winding) {}
    }
    public static class Float extends Path2D {
        public Float() {}
        public Float(int winding) {}
    }
}
