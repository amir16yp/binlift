package java.awt;
public class GridLayout implements LayoutManager {
    private final int rows, columns, hgap, vgap;
    public GridLayout() { this(1, 0, 0, 0); }
    public GridLayout(int rows, int columns) { this(rows, columns, 0, 0); }
    public GridLayout(int rows, int columns, int hgap, int vgap) { this.rows = rows; this.columns = columns; this.hgap = hgap; this.vgap = vgap; }
    private int down(int n) { return rows > 0 ? rows : (n + columns - 1) / columns; }
    private int across(int n) { return rows > 0 ? (n + rows - 1) / rows : columns; }
    public void arrange(Container p) {
        int n = p.children.size();
        if (n == 0) return;
        int r = down(n), k = across(n);
        Insets in = p.getInsets();
        int w = (p.width - in.left - in.right - (k - 1) * hgap) / k, h = (p.height - in.top - in.bottom - (r - 1) * vgap) / r;
        for (int i = 0; i < n; i++) {
            Component c = p.children.get(i);
            c.x = in.left + (i % k) * (w + hgap);
            c.y = in.top + (i / k) * (h + vgap);
            c.width = w;
            c.height = h;
        }
    }
    public Dimension size(Container p) {
        int n = p.children.size();
        if (n == 0) return new Dimension();
        int w = 0, h = 0;
        for (Component c : p.children) { Dimension d = c.getPreferredSize(); w = Math.max(w, d.width); h = Math.max(h, d.height); }
        Insets in = p.getInsets();
        return new Dimension(across(n) * (w + hgap) - hgap + in.left + in.right, down(n) * (h + vgap) - vgap + in.top + in.bottom);
    }
}
