package java.awt;
public class Container extends Component {
    java.util.ArrayList<Component> children = new java.util.ArrayList<>();
    LayoutManager layout;

    public Insets getInsets() { return new Insets(0, 0, 0, 0); }
    public void setLayout(LayoutManager l) { layout = l; repaint(); }
    public LayoutManager getLayout() { return layout; }
    public Component add(Component c) { add(c, null); return c; }
    public Component getComponent(int i) { return children.get(i); }
    public int getComponentCount() { return children.size(); }
    public Component[] getComponents() {
        Component[] all = new Component[children.size()];
        for (int i = 0; i < all.length; i++) all[i] = children.get(i);
        return all;
    }
    public Component add(String where, Component c) { add(c, where); return c; }
    public void add(Component c, Object where) {
        if (c.parent != null) c.parent.remove(c);
        c.parent = this;
        children.add(c);
        if (layout instanceof BorderLayout) ((BorderLayout) layout).put(c, where);
        repaint();
    }
    public void remove(Component c) { if (children.remove(c)) c.parent = null; repaint(); }
    public void removeAll() { for (Component c : children) c.parent = null; children.clear(); repaint(); }
    public Dimension getPreferredSize() {
        if (preferred != null) return new Dimension(preferred);
        return layout != null ? layout.size(this) : new Dimension(width, height);
    }
    protected void arrange() { if (layout != null) layout.arrange(this); }
    void validate() {
        arrange();
        for (Component c : children) c.validate();
    }
    void paintTree(Graphics2D g) {
        super.paintTree(g);
        for (Component c : children) {
            if (!c.visible) continue;
            c.paintTree(g.child(c.x, c.y, c.width, c.height));
        }
    }
    Component at(int px, int py) {
        for (int i = children.size() - 1; i >= 0; i--) {
            Component c = children.get(i);
            if (c.visible && px >= c.x && py >= c.y && px < c.x + c.width && py < c.y + c.height) return c.at(px - c.x, py - c.y);
        }
        return this;
    }
    Component firstKeyListener() {
        if (!keyListeners.isEmpty()) return this;
        for (Component c : children) {
            Component found = c.firstKeyListener();
            if (found != null) return found;
        }
        return null;
    }
}
