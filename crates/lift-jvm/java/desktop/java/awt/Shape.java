package java.awt;
/** Every shape is outlines of straight pieces: x, y, x, y... */
public interface Shape {
    float[][] outlines();
    default boolean closed() { return true; }
    default boolean contains(double px, double py) {
        boolean in = false;
        for (float[] p : outlines())
            for (int i = 0, k = p.length - 2; i < p.length; k = i, i += 2)
                if ((p[i + 1] <= py) != (p[k + 1] <= py) && p[i] + (py - p[i + 1]) * (p[k] - p[i]) / (p[k + 1] - p[i + 1]) > px) in = !in;
        return in;
    }
    default boolean contains(java.awt.geom.Point2D p) { return contains(p.getX(), p.getY()); }
    default Rectangle getBounds() {
        float l = 0, t = 0, r = 0, b = 0;
        boolean first = true;
        for (float[] p : outlines())
            for (int i = 0; i < p.length; i += 2) {
                if (first) { l = r = p[i]; t = b = p[i + 1]; first = false; }
                l = Math.min(l, p[i]); r = Math.max(r, p[i]); t = Math.min(t, p[i + 1]); b = Math.max(b, p[i + 1]);
            }
        return new Rectangle((int) l, (int) t, (int) Math.ceil(r - l), (int) Math.ceil(b - t));
    }
    default boolean intersects(double x, double y, double w, double h) {
        Rectangle r = getBounds();
        return x < r.x + r.width && x + w > r.x && y < r.y + r.height && y + h > r.y;
    }
}
