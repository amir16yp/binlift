package java.awt;
import java.awt.geom.AffineTransform;
import java.awt.image.BufferedImage;
import java.awt.image.ImageObserver;
/** Everything is triangles, some with pictures on them: the host draws those of
 * the window with Metal or WebGPU, and those of an image are filled in here. */
public abstract class Graphics {
    /** From the caller's coordinates to those of the window or the image. */
    final AffineTransform at = new AffineTransform();
    /** Where this component starts. */
    int ox, oy;
    final int cw, ch;
    int argb = 0xff000000;
    Color color = Color.black, cleared;
    GradientPaint gradient;
    AlphaComposite composite = AlphaComposite.SrcOver;
    Font font = new Font("Dialog", Font.PLAIN, 12);
    float stroke = 1;
    /** What may be drawn on. */
    int left, top, right, bottom;
    private int baseLeft, baseTop, baseRight, baseBottom;
    /** The image drawn on, or null for the window. */
    final BufferedImage target;
    /** The window's, drawn on outside paint: shown when disposed of. */
    boolean immediate;

    Graphics(int x, int y, int w, int h) {
        target = null;
        ox = x; oy = y; cw = w; ch = h;
        at.preTranslate(x, y);
        bounds(x, y, x + w, y + h);
    }
    Graphics(BufferedImage into) {
        target = into;
        cw = into.getWidth(); ch = into.getHeight();
        bounds(0, 0, cw, ch);
    }
    private void bounds(int l, int t, int r, int b) {
        left = baseLeft = l; top = baseTop = t; right = baseRight = r; bottom = baseBottom = b;
    }
    void copy(Graphics g) {
        at.setTransform(g.at);
        ox = g.ox; oy = g.oy;
        color = g.color; argb = g.argb; font = g.font; stroke = g.stroke; gradient = g.gradient; composite = g.composite; cleared = g.cleared;
        baseLeft = g.baseLeft; baseTop = g.baseTop; baseRight = g.baseRight; baseBottom = g.baseBottom;
        left = g.left; top = g.top; right = g.right; bottom = g.bottom;
        immediate = g.immediate;
    }
    /** What a component inside this one draws with. */
    Graphics2D child(int x, int y, int w, int h) {
        Graphics2D g = new Graphics2D(ox + x, oy + y, w, h);
        g.left = Math.max(g.left, left); g.top = Math.max(g.top, top);
        g.right = Math.min(g.right, right); g.bottom = Math.min(g.bottom, bottom);
        return g;
    }

    static native void triangle(float x0, float y0, int c0, float x1, float y1, int c1, float x2, float y2, int c2, int left, int top, int right, int bottom);
    static native void textured(int texture, float x0, float y0, float u0, float v0, float x1, float y1, float u1, float v1,
        float x2, float y2, float u2, float v2, int argb, int left, int top, int right, int bottom);
    /** The host's picture of the text: its width, height and baseline go to `info`. */
    static native int textTexture(String s, int size, int style, int[] info);
    static native int[] textPixels(String s, int size, int style, int[] info);
    static native int textWidth(String s, int size, int style);

    public abstract Graphics create();
    public Graphics create(int x, int y, int w, int h) {
        Graphics g = create();
        g.translate(x, y);
        g.clipRect(0, 0, w, h);
        return g;
    }
    public void dispose() { if (immediate) Toolkit.show(); }
    public void setColor(Color c) { if (c != null) { color = c; argb = c.argb; gradient = null; } }
    public Color getColor() { return color; }
    public void setFont(Font f) { if (f != null) font = f; }
    public Font getFont() { return font; }
    public FontMetrics getFontMetrics() { return new FontMetrics(font); }
    public FontMetrics getFontMetrics(Font f) { return new FontMetrics(f); }
    public void translate(int x, int y) { at.translate(x, y); }
    public void setXORMode(Color c) {}
    public void setPaintMode() {}

    public void setClip(int x, int y, int w, int h) {
        left = baseLeft; top = baseTop; right = baseRight; bottom = baseBottom;
        clipRect(x, y, w, h);
    }
    public void setClip(Shape s) {
        if (s == null) { left = baseLeft; top = baseTop; right = baseRight; bottom = baseBottom; return; }
        Rectangle r = s.getBounds();
        setClip(r.x, r.y, r.width, r.height);
    }
    /** Clips to the rectangle around it, if it has been turned. */
    public void clipRect(int x, int y, int w, int h) {
        float ax = px(x, y), ay = py(x, y), bx = px(x + w, y), by = py(x + w, y);
        float cx = px(x + w, y + h), cy = py(x + w, y + h), dx = px(x, y + h), dy = py(x, y + h);
        left = Math.max(left, Math.round(Math.min(Math.min(ax, bx), Math.min(cx, dx))));
        top = Math.max(top, Math.round(Math.min(Math.min(ay, by), Math.min(cy, dy))));
        right = Math.min(right, Math.round(Math.max(Math.max(ax, bx), Math.max(cx, dx))));
        bottom = Math.min(bottom, Math.round(Math.max(Math.max(ay, by), Math.max(cy, dy))));
    }
    public Rectangle getClipBounds() {
        int x = (int) (left - at.getTranslateX()), y = (int) (top - at.getTranslateY());
        return new Rectangle(x, y, Math.max(0, right - left), Math.max(0, bottom - top));
    }
    public Shape getClip() { return getClipBounds(); }

    private float px(float x, float y) { return (float) (at.getScaleX() * x + at.getShearX() * y + at.getTranslateX()); }
    private float py(float x, float y) { return (float) (at.getShearY() * x + at.getScaleY() * y + at.getTranslateY()); }
    private int shade(float x, float y) {
        int c = gradient != null ? gradient.at(x, y) : argb;
        return composite.alpha >= 1 ? c : fade(c);
    }
    private int fade(int c) { return (int) ((c >>> 24) * composite.alpha) << 24 | c & 0xffffff; }

    void tri(float x0, float y0, float x1, float y1, float x2, float y2) {
        int c0 = shade(x0, y0), c1 = gradient == null ? c0 : shade(x1, y1), c2 = gradient == null ? c0 : shade(x2, y2);
        float ax = px(x0, y0), ay = py(x0, y0), bx = px(x1, y1), by = py(x1, y1), cx = px(x2, y2), cy = py(x2, y2);
        if (target == null) triangle(ax, ay, c0, bx, by, c1, cx, cy, c2, left, top, right, bottom);
        else target.fill(ax, ay, bx, by, cx, cy, c0, composite.rule, left, top, right, bottom);
    }
    private void quad(float x0, float y0, float x1, float y1, float x2, float y2, float x3, float y3) {
        tri(x0, y0, x1, y1, x2, y2);
        tri(x0, y0, x2, y2, x3, y3);
    }
    void segment(float x0, float y0, float x1, float y1) {
        float dx = x1 - x0, dy = y1 - y0, len = (float) Math.sqrt(dx * dx + dy * dy);
        if (len == 0) { dx = 1; dy = 0; len = 1; }
        float h = stroke / 2, ux = dx / len * h, uy = dy / len * h;
        x0 -= ux; y0 -= uy; x1 += ux; y1 += uy;
        quad(x0 - uy, y0 + ux, x1 - uy, y1 + ux, x1 + uy, y1 - ux, x0 + uy, y0 - ux);
    }
    public void fillRect(int x, int y, int w, int h) {
        if (w > 0 && h > 0) quad(x, y, x + w, y, x + w, y + h, x, y + h);
    }
    public void clearRect(int x, int y, int w, int h) {
        int keep = argb;
        GradientPaint g = gradient;
        AlphaComposite c = composite;
        gradient = null;
        composite = AlphaComposite.Src;
        argb = cleared != null ? cleared.argb : target != null && target.hasAlpha() ? 0 : 0xffeeeeee;
        fillRect(x, y, w, h);
        argb = keep;
        gradient = g;
        composite = c;
    }
    public void drawLine(int x0, int y0, int x1, int y1) { segment(x0 + 0.5f, y0 + 0.5f, x1 + 0.5f, y1 + 0.5f); }
    public void drawRect(int x, int y, int w, int h) {
        drawLine(x, y, x + w, y);
        drawLine(x + w, y, x + w, y + h);
        drawLine(x + w, y + h, x, y + h);
        drawLine(x, y + h, x, y);
    }
    public void fill3DRect(int x, int y, int w, int h, boolean raised) { fillRect(x, y, w, h); }
    public void draw3DRect(int x, int y, int w, int h, boolean raised) { drawRect(x, y, w, h); }
    private void arc(float cx, float cy, float rx, float ry, double from, double sweep, boolean fill) {
        int n = 4 + (int) (Math.max(rx, ry) * Math.abs(sweep) / 6);
        if (n > 90) n = 90;
        float px = 0, py = 0;
        for (int i = 0; i <= n; i++) {
            double a = from + sweep * i / n;
            float x = cx + rx * (float) Math.cos(a), y = cy - ry * (float) Math.sin(a);
            if (i > 0) { if (fill) tri(cx, cy, px, py, x, y); else segment(px, py, x, y); }
            px = x;
            py = y;
        }
    }
    public void fillOval(int x, int y, int w, int h) { fillArc(x, y, w, h, 0, 360); }
    public void drawOval(int x, int y, int w, int h) { drawArc(x, y, w, h, 0, 360); }
    public void fillArc(int x, int y, int w, int h, int start, int sweep) {
        arc(x + w / 2f, y + h / 2f, w / 2f, h / 2f, Math.toRadians(start), Math.toRadians(sweep), true);
    }
    public void drawArc(int x, int y, int w, int h, int start, int sweep) {
        arc(x + w / 2f + 0.5f, y + h / 2f + 0.5f, w / 2f, h / 2f, Math.toRadians(start), Math.toRadians(sweep), false);
    }
    public void fillRoundRect(int x, int y, int w, int h, int aw, int ah) {
        float rx = Math.min(aw, w) / 2f, ry = Math.min(ah, h) / 2f;
        quad(x + rx, y, x + w - rx, y, x + w - rx, y + h, x + rx, y + h);
        quad(x, y + ry, x + rx, y + ry, x + rx, y + h - ry, x, y + h - ry);
        quad(x + w - rx, y + ry, x + w, y + ry, x + w, y + h - ry, x + w - rx, y + h - ry);
        double q = Math.PI / 2;
        arc(x + w - rx, y + ry, rx, ry, 0, q, true);
        arc(x + rx, y + ry, rx, ry, q, q, true);
        arc(x + rx, y + h - ry, rx, ry, 2 * q, q, true);
        arc(x + w - rx, y + h - ry, rx, ry, 3 * q, q, true);
    }
    public void drawRoundRect(int x, int y, int w, int h, int aw, int ah) {
        float rx = Math.min(aw, w) / 2f, ry = Math.min(ah, h) / 2f;
        segment(x + rx, y, x + w - rx, y);
        segment(x + rx, y + h, x + w - rx, y + h);
        segment(x, y + ry, x, y + h - ry);
        segment(x + w, y + ry, x + w, y + h - ry);
        double q = Math.PI / 2;
        arc(x + w - rx, y + ry, rx, ry, 0, q, false);
        arc(x + rx, y + ry, rx, ry, q, q, false);
        arc(x + rx, y + h - ry, rx, ry, 2 * q, q, false);
        arc(x + w - rx, y + h - ry, rx, ry, 3 * q, q, false);
    }
    public void drawPolyline(int[] x, int[] y, int n) { for (int i = 1; i < n; i++) drawLine(x[i - 1], y[i - 1], x[i], y[i]); }
    public void drawPolygon(int[] x, int[] y, int n) {
        drawPolyline(x, y, n);
        if (n > 1) drawLine(x[n - 1], y[n - 1], x[0], y[0]);
    }
    public void drawPolygon(Polygon p) { drawPolygon(p.xpoints, p.ypoints, p.npoints); }
    public void fillPolygon(Polygon p) { fillPolygon(p.xpoints, p.ypoints, p.npoints); }
    public void fillPolygon(int[] x, int[] y, int n) {
        float[] p = new float[n * 2];
        for (int i = 0; i < n; i++) { p[i * 2] = x[i]; p[i * 2 + 1] = y[i]; }
        polygon(p);
    }
    /** By the even-odd rule, a trapezoid between each two heights at which corners are. */
    void polygon(float[] p) {
        int n = p.length / 2;
        if (n < 3) return;
        float[] rows = new float[n];
        for (int i = 0; i < n; i++) rows[i] = p[i * 2 + 1];
        java.util.Arrays.sort(rows);
        int[] edge = new int[n];
        float[] cross = new float[n];
        for (int r = 0; r + 1 < n; r++) {
            float from = rows[r], to = rows[r + 1];
            if (to <= from) continue;
            float mid = (from + to) / 2;
            int count = 0;
            for (int i = 0, k = n - 1; i < n; k = i++) {
                float yi = p[i * 2 + 1], yk = p[k * 2 + 1];
                if ((yi <= mid) != (yk <= mid)) {
                    float x = p[i * 2] + (mid - yi) * (p[k * 2] - p[i * 2]) / (yk - yi);
                    int j = count++;
                    for (; j > 0 && cross[j - 1] > x; j--) { cross[j] = cross[j - 1]; edge[j] = edge[j - 1]; }
                    cross[j] = x;
                    edge[j] = i;
                }
            }
            for (int i = 0; i + 1 < count; i += 2)
                quad(along(p, edge[i], from), from, along(p, edge[i + 1], from), from, along(p, edge[i + 1], to), to, along(p, edge[i], to), to);
        }
    }
    private static float along(float[] p, int i, float y) {
        int k = (i == 0 ? p.length / 2 : i) - 1;
        float yi = p[i * 2 + 1], yk = p[k * 2 + 1];
        return p[i * 2] + (y - yi) * (p[k * 2] - p[i * 2]) / (yk - yi);
    }

    public void drawString(String s, int x, int y) { string(s, x, y); }
    public void drawChars(char[] c, int off, int n, int x, int y) { drawString(new String(c, off, n), x, y); }
    void string(String s, float x, float y) {
        if (s == null || s.length() == 0) return;
        int[] info = new int[3];
        int tint = shade(x, y);
        if (target == null) {
            int texture = textTexture(s, font.size, font.code(), info);
            float l = x - 1, t = y - info[2], r = l + info[0], b = t + info[1];
            picture(texture, null, l, t, r, b, 0, 0, 1, 1, tint);
        } else {
            int[] pixels = textPixels(s, font.size, font.code(), info);
            BufferedImage words = new BufferedImage(info[0], info[1], pixels);
            float l = x - 1, t = y - info[2];
            picture(0, words, l, t, l + info[0], t + info[1], 0, 0, 1, 1, tint);
        }
    }
    /* A rectangle of a picture: on the window by its texture, on an image from
     * `source`. The texture's coordinates run from 0 to 1. */
    private void picture(int texture, BufferedImage source, float x0, float y0, float x1, float y1, float u0, float v0, float u1, float v1, int tint) {
        float ax = px(x0, y0), ay = py(x0, y0), bx = px(x1, y0), by = py(x1, y0);
        float cx = px(x1, y1), cy = py(x1, y1), dx = px(x0, y1), dy = py(x0, y1);
        if (target == null) {
            textured(texture, ax, ay, u0, v0, bx, by, u1, v0, cx, cy, u1, v1, tint, left, top, right, bottom);
            textured(texture, ax, ay, u0, v0, cx, cy, u1, v1, dx, dy, u0, v1, tint, left, top, right, bottom);
        } else {
            target.paste(source, ax, ay, u0, v0, bx, by, u1, v0, cx, cy, u1, v1, tint, composite.rule, left, top, right, bottom);
            target.paste(source, ax, ay, u0, v0, cx, cy, u1, v1, dx, dy, u0, v1, tint, composite.rule, left, top, right, bottom);
        }
    }
    /** The part sx..sw of an image, into a rectangle. */
    void image(BufferedImage b, float x, float y, float w, float h, float sx, float sy, float sx1, float sy1) {
        float u0 = sx / b.getWidth(), v0 = sy / b.getHeight(), u1 = sx1 / b.getWidth(), v1 = sy1 / b.getHeight();
        int tint = fade(0xffffffff);
        if (target != null) { picture(0, b, x, y, x + w, y + h, u0, v0, u1, v1, tint); return; }
        /* 2 and up marks a picture with colours of its own. */
        picture(b.texture(), null, x, y, x + w, y + h, u0 + 2, v0, u1 + 2, v1, tint);
        if (immediate && w >= cw && h >= ch) Toolkit.show();
    }
    public boolean drawImage(Image img, int x, int y, ImageObserver o) {
        if (img == null) return true;
        BufferedImage b = img.pixels();
        image(b, x, y, b.getWidth(), b.getHeight(), 0, 0, b.getWidth(), b.getHeight());
        return true;
    }
    public boolean drawImage(Image img, int x, int y, int w, int h, ImageObserver o) {
        if (img == null) return true;
        BufferedImage b = img.pixels();
        image(b, x, y, w, h, 0, 0, b.getWidth(), b.getHeight());
        return true;
    }
    public boolean drawImage(Image img, int x, int y, Color back, ImageObserver o) {
        if (img == null) return true;
        BufferedImage b = img.pixels();
        return drawImage(img, x, y, b.getWidth(), b.getHeight(), back, o);
    }
    public boolean drawImage(Image img, int x, int y, int w, int h, Color back, ImageObserver o) {
        Color keep = color;
        setColor(back);
        fillRect(x, y, w, h);
        setColor(keep);
        return drawImage(img, x, y, w, h, o);
    }
    public boolean drawImage(Image img, int dx0, int dy0, int dx1, int dy1, int sx0, int sy0, int sx1, int sy1, ImageObserver o) {
        if (img == null) return true;
        image(img.pixels(), dx0, dy0, dx1 - dx0, dy1 - dy0, sx0, sy0, sx1, sy1);
        return true;
    }
    public boolean drawImage(Image img, int dx0, int dy0, int dx1, int dy1, int sx0, int sy0, int sx1, int sy1, Color back, ImageObserver o) {
        return drawImage(img, dx0, dy0, dx1, dy1, sx0, sy0, sx1, sy1, o);
    }
}
