package java.awt.image;
import java.awt.*;
/** Pixels of its own, as 0xAARRGGBB whatever the type. */
public class BufferedImage extends Image implements RenderedImage {
    public static final int TYPE_CUSTOM = 0, TYPE_INT_RGB = 1, TYPE_INT_ARGB = 2, TYPE_INT_ARGB_PRE = 3, TYPE_INT_BGR = 4,
        TYPE_3BYTE_BGR = 5, TYPE_4BYTE_ABGR = 6, TYPE_BYTE_GRAY = 10;
    final int[] data;
    private final int width, height, type;
    private int texture;
    private boolean changed = true, shared;

    public BufferedImage(int w, int h, int type) {
        width = w; height = h; this.type = type;
        data = new int[w * h];
        if (!hasAlpha()) java.util.Arrays.fill(data, 0xff000000);
    }
    public BufferedImage(int w, int h, int[] pixels) { width = w; height = h; type = TYPE_INT_ARGB; data = pixels; }
    public boolean hasAlpha() { return type == TYPE_INT_ARGB || type == TYPE_INT_ARGB_PRE || type == TYPE_4BYTE_ABGR; }
    public int getWidth() { return width; }
    public int getHeight() { return height; }
    public int getType() { return type; }
    public BufferedImage pixels() { return this; }
    public int getRGB(int x, int y) {
        if (x < 0 || y < 0 || x >= width || y >= height) throw new ArrayIndexOutOfBoundsException("Coordinate out of bounds!");
        return hasAlpha() ? data[y * width + x] : data[y * width + x] | 0xff000000;
    }
    public void setRGB(int x, int y, int argb) {
        if (x < 0 || y < 0 || x >= width || y >= height) throw new ArrayIndexOutOfBoundsException("Coordinate out of bounds!");
        data[y * width + x] = hasAlpha() ? argb : argb | 0xff000000;
        changed = true;
    }
    public int[] getRGB(int x, int y, int w, int h, int[] into, int off, int scan) {
        if (into == null) into = new int[off + h * scan];
        for (int r = 0; r < h; r++) System.arraycopy(data, (y + r) * width + x, into, off + r * scan, w);
        if (!hasAlpha())
            for (int r = 0; r < h; r++)
                for (int c = 0; c < w; c++) into[off + r * scan + c] |= 0xff000000;
        return into;
    }
    public void setRGB(int x, int y, int w, int h, int[] from, int off, int scan) {
        for (int r = 0; r < h; r++)
            for (int c = 0; c < w; c++) setRGB(x + c, y + r, from[off + r * scan + c]);
    }
    /** A copy: drawing on it does not change the image it was cut from. */
    public BufferedImage getSubimage(int x, int y, int w, int h) {
        BufferedImage b = new BufferedImage(w, h, type);
        getRGB(x, y, w, h, b.data, 0, w);
        return b;
    }
    public BufferedImage scaled(int w, int h) {
        BufferedImage b = new BufferedImage(w, h, TYPE_INT_ARGB);
        for (int y = 0; y < h; y++)
            for (int x = 0; x < w; x++) b.data[y * w + x] = data[y * height / h * width + x * width / w];
        return b;
    }
    /** Whoever holds the raster writes when they like: such an image is sent every time. */
    public WritableRaster getRaster() { shared = true; return new WritableRaster(this); }
    public Graphics2D createGraphics() { return new Canvas2D(this); }
    public Graphics getGraphics() { return createGraphics(); }
    private static final class Canvas2D extends Graphics2D {
        Canvas2D(BufferedImage b) { super(b); }
    }

    private static native int upload(int texture, int[] data, int w, int h, Object owner);
    public int texture() {
        if (changed || shared || texture == 0) texture = upload(texture, opaque(), width, height, this);
        changed = false;
        return texture;
    }

    /* Whoever writes the raster of an image without alpha may leave those bits
     * as anything. */
    private int[] solid;
    private int[] opaque() {
        if (hasAlpha() || !shared) return data;
        if (solid == null) solid = new int[data.length];
        for (int i = 0; i < data.length; i++) solid[i] = data[i] | 0xff000000;
        return solid;
    }
    private void blend(int i, int c, int rule) {
        changed = true;
        if (rule == AlphaComposite.SRC) { data[i] = hasAlpha() ? c : c | 0xff000000; return; }
        if (rule == AlphaComposite.CLEAR) { data[i] = hasAlpha() ? 0 : 0xff000000; return; }
        int a = c >>> 24;
        if (a == 255) { data[i] = c; return; }
        if (a == 0) return;
        int d = data[i], da = hasAlpha() ? d >>> 24 : 255;
        int under = da * (255 - a) / 255, out = a + under;
        int r = ((c >> 16 & 255) * a + (d >> 16 & 255) * under) / out;
        int g = ((c >> 8 & 255) * a + (d >> 8 & 255) * under) / out;
        int b = ((c & 255) * a + (d & 255) * under) / out;
        data[i] = out << 24 | r << 16 | g << 8 | b;
    }
    private static float edge(float ax, float ay, float bx, float by, float x, float y) { return (bx - ax) * (y - ay) - (by - ay) * (x - ax); }
    /* Whether a centre on an edge belongs to this side of it, so that two
     * triangles that share an edge do not both paint it. */
    private static boolean owns(float ax, float ay, float bx, float by) { return ay == by ? bx > ax : by < ay; }

    public void fill(float ax, float ay, float bx, float by, float cx, float cy, int c, int rule, int left, int top, int right, int bottom) {
        paste(null, ax, ay, 0, 0, bx, by, 0, 0, cx, cy, 0, 0, c, rule, left, top, right, bottom);
    }
    public void paste(BufferedImage source, float ax, float ay, float au, float av, float bx, float by, float bu, float bv,
            float cx, float cy, float cu, float cv, int tint, int rule, int left, int top, int right, int bottom) {
        float area = edge(ax, ay, bx, by, cx, cy);
        if (area == 0) return;
        if (area < 0) {
            float t = bx; bx = cx; cx = t; t = by; by = cy; cy = t; t = bu; bu = cu; cu = t; t = bv; bv = cv; cv = t;
            area = -area;
        }
        int x0 = Math.max(Math.max(left, 0), (int) Math.floor(Math.min(ax, Math.min(bx, cx))));
        int y0 = Math.max(Math.max(top, 0), (int) Math.floor(Math.min(ay, Math.min(by, cy))));
        int x1 = Math.min(Math.min(right, width), (int) Math.ceil(Math.max(ax, Math.max(bx, cx))));
        int y1 = Math.min(Math.min(bottom, height), (int) Math.ceil(Math.max(ay, Math.max(by, cy))));
        boolean ab = owns(ax, ay, bx, by), bc = owns(bx, by, cx, cy), ca = owns(cx, cy, ax, ay);
        for (int y = y0; y < y1; y++)
            for (int x = x0; x < x1; x++) {
                float wc = edge(ax, ay, bx, by, x + 0.5f, y + 0.5f), wa = edge(bx, by, cx, cy, x + 0.5f, y + 0.5f), wb = edge(cx, cy, ax, ay, x + 0.5f, y + 0.5f);
                if (wc < 0 || wa < 0 || wb < 0 || wc == 0 && !ab || wa == 0 && !bc || wb == 0 && !ca) continue;
                int c = tint;
                if (source != null) {
                    float u = (wa * au + wb * bu + wc * cu) / area, v = (wa * av + wb * bv + wc * cv) / area;
                    int sx = Math.min(source.width - 1, Math.max(0, (int) (u * source.width)));
                    int sy = Math.min(source.height - 1, Math.max(0, (int) (v * source.height)));
                    int p = source.data[sy * source.width + sx] | (source.hasAlpha() ? 0 : 0xff000000);
                    c = (p >>> 24) * (tint >>> 24) / 255 << 24
                        | (p >> 16 & 255) * (tint >> 16 & 255) / 255 << 16
                        | (p >> 8 & 255) * (tint >> 8 & 255) / 255 << 8
                        | (p & 255) * (tint & 255) / 255;
                }
                blend(y * width + x, c, rule);
            }
    }

    /* Decoding is the system's: PNG, JPEG, GIF and the rest. */
    private static native int[] decode(byte[] bytes, int[] size);
    public static BufferedImage decoded(byte[] bytes) {
        int[] size = new int[2];
        int[] pixels = decode(bytes, size);
        return pixels == null ? null : new BufferedImage(size[0], size[1], pixels);
    }
}
