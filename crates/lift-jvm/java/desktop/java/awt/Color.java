package java.awt;
public class Color implements Paint {
    final int argb;
    public Color(int r, int g, int b) { this(r, g, b, 255); }
    public Color(int r, int g, int b, int a) { argb = (a & 255) << 24 | (r & 255) << 16 | (g & 255) << 8 | (b & 255); }
    public Color(int rgb) { argb = 0xff000000 | rgb; }
    public Color(float r, float g, float b) { this((int) (r * 255 + 0.5f), (int) (g * 255 + 0.5f), (int) (b * 255 + 0.5f)); }
    public int getRed() { return argb >> 16 & 255; }
    public int getGreen() { return argb >> 8 & 255; }
    public int getBlue() { return argb & 255; }
    public int getAlpha() { return argb >>> 24; }
    public int getRGB() { return argb; }
    public static Color decode(String s) { return new Color(Integer.decode(s)); }
    public Color(int argb, boolean alpha) { this.argb = alpha ? argb : 0xff000000 | argb; }
    public Color darker() { return new Color(getRed() * 7 / 10, getGreen() * 7 / 10, getBlue() * 7 / 10, getAlpha()); }
    public Color brighter() { return new Color(up(getRed()), up(getGreen()), up(getBlue()), getAlpha()); }
    private static int up(int v) { return Math.min(255, Math.max(v, 3) * 10 / 7); }
    public static Color getHSBColor(float h, float s, float b) {
        h = (h - (float) Math.floor(h)) * 6;
        float f = h - (int) h, p = b * (1 - s), q = b * (1 - s * f), t = b * (1 - s * (1 - f));
        switch ((int) h) {
            case 0: return new Color(b, t, p);
            case 1: return new Color(q, b, p);
            case 2: return new Color(p, b, t);
            case 3: return new Color(p, q, b);
            case 4: return new Color(t, p, b);
            default: return new Color(b, p, q);
        }
    }
    public boolean equals(Object o) { return o instanceof Color && ((Color) o).argb == argb; }
    public int hashCode() { return argb; }
    public static final Color white = new Color(255, 255, 255), lightGray = new Color(192, 192, 192), gray = new Color(128, 128, 128),
        darkGray = new Color(64, 64, 64), black = new Color(0, 0, 0), red = new Color(255, 0, 0), pink = new Color(255, 175, 175),
        orange = new Color(255, 200, 0), yellow = new Color(255, 255, 0), green = new Color(0, 255, 0),
        magenta = new Color(255, 0, 255), cyan = new Color(0, 255, 255), blue = new Color(0, 0, 255);
    public static final Color WHITE = white, LIGHT_GRAY = lightGray, GRAY = gray, DARK_GRAY = darkGray, BLACK = black, RED = red,
        PINK = pink, ORANGE = orange, YELLOW = yellow, GREEN = green, MAGENTA = magenta, CYAN = cyan, BLUE = blue;
}
