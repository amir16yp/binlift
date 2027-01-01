package java.awt;
public class Font {
    public static final int PLAIN = 0, BOLD = 1, ITALIC = 2;
    public static final String MONOSPACED = "Monospaced", SANS_SERIF = "SansSerif", SERIF = "Serif", DIALOG = "Dialog";
    final String name;
    final int style, size;
    public Font(String name, int style, int size) { this.name = name; this.style = style; this.size = size; }
    public int getSize() { return size; }
    public Font deriveFont(float s) { return new Font(name, style, (int) s); }
    public Font deriveFont(int st) { return new Font(name, st, size); }
    public Font deriveFont(int st, float s) { return new Font(name, st, (int) s); }
    public boolean isBold() { return (style & BOLD) != 0; }
    public boolean isItalic() { return (style & ITALIC) != 0; }
    public String getFamily() { return name; }
    public int getStyle() { return style; }
    public String getName() { return name; }
    /** What the host draws with: the style, and 4 for a fixed width, 8 for serifs. */
    int code() {
        int c = style & 3;
        if (name != null && (name.startsWith("Mono") || name.startsWith("Courier"))) c |= 4;
        if (name != null && (name.equals("Serif") || name.startsWith("Times"))) c |= 8;
        return c;
    }
}
