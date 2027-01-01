package java.awt;
public class FontMetrics {
    private final Font font;
    FontMetrics(Font f) { font = f; }
    public int stringWidth(String s) { return Graphics.textWidth(s, font.size, font.code()); }
    public int getAscent() { return font.size * 4 / 5 + 1; }
    public int getDescent() { return font.size / 5 + 1; }
    public int getHeight() { return getAscent() + getDescent() + 1; }
}
