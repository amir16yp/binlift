package java.awt;
public class GradientPaint implements Paint {
    final float x0, y0, x1, y1;
    final Color from, to;
    final boolean cyclic;
    public GradientPaint(float x1, float y1, Color c1, float x2, float y2, Color c2) { this(x1, y1, c1, x2, y2, c2, false); }
    public GradientPaint(float x1, float y1, Color c1, float x2, float y2, Color c2, boolean cyclic) {
        x0 = x1; y0 = y1; from = c1; this.x1 = x2; this.y1 = y2; to = c2; this.cyclic = cyclic;
    }
    int at(float x, float y) {
        float dx = x1 - x0, dy = y1 - y0, n = dx * dx + dy * dy;
        float t = n == 0 ? 0 : ((x - x0) * dx + (y - y0) * dy) / n;
        t = t < 0 ? 0 : t > 1 ? 1 : t;
        int out = 0;
        for (int s = 0; s < 32; s += 8) {
            int a = from.argb >>> s & 255, b = to.argb >>> s & 255;
            out |= (int) (a + (b - a) * t) << s;
        }
        return out;
    }
}
