package java.awt;
public class BorderLayout implements LayoutManager {
    public static final String NORTH = "North", SOUTH = "South", EAST = "East", WEST = "West", CENTER = "Center";
    private Component bar, north, south, east, west, center;
    public BorderLayout() {}
    public BorderLayout(int hgap, int vgap) {}
    void put(Component c, Object where) {
        if (c instanceof TopBar) bar = c;
        else if (NORTH.equals(where)) north = c;
        else if (SOUTH.equals(where)) south = c;
        else if (EAST.equals(where)) east = c;
        else if (WEST.equals(where)) west = c;
        else center = c;
    }
    private static boolean in(Container p, Component c) { return c != null && c.parent == p && c.visible; }
    public void arrange(Container p) {
        Insets i = p.getInsets();
        int l = i.left, t = i.top, r = p.width - i.right, b = p.height - i.bottom;
        if (in(p, bar)) { int h = bar.getPreferredSize().height; place(bar, l, t, r - l, h); t += h; }
        if (in(p, north)) { int h = north.getPreferredSize().height; place(north, l, t, r - l, h); t += h; }
        if (in(p, south)) { int h = south.getPreferredSize().height; place(south, l, b - h, r - l, h); b -= h; }
        if (in(p, west)) { int w = west.getPreferredSize().width; place(west, l, t, w, b - t); l += w; }
        if (in(p, east)) { int w = east.getPreferredSize().width; place(east, r - w, t, w, b - t); r -= w; }
        if (in(p, center)) place(center, l, t, r - l, b - t);
    }
    private static void place(Component c, int x, int y, int w, int h) { c.x = x; c.y = y; c.width = w; c.height = h; }
    public Dimension size(Container p) {
        Dimension c = in(p, center) ? center.getPreferredSize() : new Dimension();
        int w = c.width, h = c.height;
        if (in(p, west)) { Dimension d = west.getPreferredSize(); w += d.width; h = Math.max(h, d.height); }
        if (in(p, east)) { Dimension d = east.getPreferredSize(); w += d.width; h = Math.max(h, d.height); }
        if (in(p, north)) { Dimension d = north.getPreferredSize(); h += d.height; w = Math.max(w, d.width); }
        if (in(p, south)) { Dimension d = south.getPreferredSize(); h += d.height; w = Math.max(w, d.width); }
        if (in(p, bar)) { Dimension d = bar.getPreferredSize(); h += d.height; w = Math.max(w, d.width); }
        Insets i = p.getInsets();
        return new Dimension(w + i.left + i.right, h + i.top + i.bottom);
    }
}
