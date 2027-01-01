package java.awt;
public class FlowLayout implements LayoutManager {
    public static final int LEFT = 0, CENTER = 1, RIGHT = 2;
    private final int align, hgap, vgap;
    public FlowLayout() { this(CENTER, 5, 5); }
    public FlowLayout(int align) { this(align, 5, 5); }
    public FlowLayout(int align, int hgap, int vgap) { this.align = align; this.hgap = hgap; this.vgap = vgap; }
    public void arrange(Container p) {
        Insets in = p.getInsets();
        int from = 0, y = vgap + in.top, room = p.width - in.left - in.right;
        while (from < p.children.size()) {
            int width = hgap, height = 0, to = from;
            for (; to < p.children.size(); to++) {
                Dimension d = p.children.get(to).getPreferredSize();
                if (to > from && width + d.width + hgap > room) break;
                width += d.width + hgap;
                height = Math.max(height, d.height);
            }
            int x = in.left + (align == LEFT ? 0 : align == RIGHT ? room - width : (room - width) / 2) + hgap;
            for (; from < to; from++) {
                Component c = p.children.get(from);
                Dimension d = c.getPreferredSize();
                c.x = x; c.y = y; c.width = d.width; c.height = d.height;
                x += d.width + hgap;
            }
            y += height + vgap;
        }
    }
    public Dimension size(Container p) {
        int w = hgap, h = 0;
        for (Component c : p.children) { Dimension d = c.getPreferredSize(); w += d.width + hgap; h = Math.max(h, d.height); }
        Insets in = p.getInsets();
        return new Dimension(w + in.left + in.right, h + 2 * vgap + in.top + in.bottom);
    }
}
