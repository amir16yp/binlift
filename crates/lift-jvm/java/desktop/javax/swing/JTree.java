package javax.swing;
import java.awt.*;
import java.awt.event.*;
import java.util.ArrayList;
import java.util.HashSet;
import javax.swing.event.*;
import javax.swing.tree.*;
public class JTree extends JComponent {
    private TreeModel model;
    private final HashSet<Object> open = new HashSet<>();
    private final ArrayList<TreeSelectionListener> listeners = new ArrayList<>();
    private TreePath selected;
    private boolean rootVisible = true;
    private int rowHeight;
    public JTree() { this(sample()); }
    public JTree(TreeNode root) { this(new DefaultTreeModel(root)); }
    public JTree(TreeModel m) { setFocusable(true); setBackground(Color.white); setModel(m); }
    public JTree(Object[] items) {
        DefaultMutableTreeNode root = new DefaultMutableTreeNode("root");
        for (Object o : items) root.add(new DefaultMutableTreeNode(o));
        setFocusable(true);
        setBackground(Color.white);
        setModel(new DefaultTreeModel(root));
        rootVisible = false;
    }
    private static DefaultMutableTreeNode sample() {
        DefaultMutableTreeNode root = new DefaultMutableTreeNode("JTree");
        String[][] all = {{"colors", "blue", "violet", "red", "yellow"}, {"sports", "basketball", "soccer", "football", "hockey"}, {"food", "hot dogs", "pizza", "ravioli", "bananas"}};
        for (String[] group : all) {
            DefaultMutableTreeNode n = new DefaultMutableTreeNode(group[0]);
            for (int i = 1; i < group.length; i++) n.add(new DefaultMutableTreeNode(group[i]));
            root.add(n);
        }
        return root;
    }
    public TreeModel getModel() { return model; }
    public void setModel(TreeModel m) {
        model = m;
        selected = null;
        open.clear();
        if (m.getRoot() != null) open.add(m.getRoot());
        if (m instanceof DefaultTreeModel) ((DefaultTreeModel) m).watch(this::revalidate);
        revalidate();
    }
    public TreeSelectionModel getSelectionModel() {
        return new TreeSelectionModel() {
            public void setSelectionMode(int mode) {}
            public TreePath getSelectionPath() { return selected; }
        };
    }
    public void addTreeSelectionListener(TreeSelectionListener l) { listeners.add(l); }
    public TreePath getSelectionPath() { return selected; }
    public Object getLastSelectedPathComponent() { return selected == null ? null : selected.getLastPathComponent(); }
    public void setSelectionPath(TreePath p) {
        if (java.util.Objects.equals(p, selected)) return;
        TreeSelectionEvent e = new TreeSelectionEvent(this, p, selected);
        selected = p;
        for (TreeSelectionListener l : listeners) l.valueChanged(e);
        repaint();
    }
    public void clearSelection() { setSelectionPath(null); }
    public void setRootVisible(boolean v) { rootVisible = v; revalidate(); }
    public void setShowsRootHandles(boolean v) {}
    public void setRowHeight(int h) { rowHeight = h; revalidate(); }
    public int getRowHeight() { return rowHeight > 0 ? rowHeight : used().getSize() + 6; }

    /* The paths that show, from the top. */
    private ArrayList<TreePath> rows() {
        ArrayList<TreePath> out = new ArrayList<>();
        if (model.getRoot() != null) add(new TreePath(model.getRoot()), out);
        return out;
    }
    private void add(TreePath p, ArrayList<TreePath> out) {
        Object node = p.getLastPathComponent();
        boolean hidden = !rootVisible && p.getPathCount() == 1;
        if (!hidden) out.add(p);
        if (hidden || open.contains(node))
            for (int i = 0; i < model.getChildCount(node); i++) add(p.pathByAddingChild(model.getChild(node, i)), out);
    }
    public int getRowCount() { return rows().size(); }
    public TreePath getPathForRow(int row) { ArrayList<TreePath> all = rows(); return row >= 0 && row < all.size() ? all.get(row) : null; }
    public int getRowForPath(TreePath p) { return rows().indexOf(p); }
    public int getRowForLocation(int x, int y) { int r = y / getRowHeight(); return y >= 0 && r < getRowCount() ? r : -1; }
    public TreePath getPathForLocation(int x, int y) { return getPathForRow(getRowForLocation(x, y)); }
    public void setSelectionRow(int row) { setSelectionPath(getPathForRow(row)); }
    public boolean isExpanded(TreePath p) { return open.contains(p.getLastPathComponent()); }
    public boolean isExpanded(int row) { TreePath p = getPathForRow(row); return p != null && isExpanded(p); }
    public void expandPath(TreePath p) {
        for (TreePath at = p; at != null; at = at.getParentPath()) open.add(at.getLastPathComponent());
        revalidate();
    }
    public void collapsePath(TreePath p) { open.remove(p.getLastPathComponent()); revalidate(); }
    public void expandRow(int row) { TreePath p = getPathForRow(row); if (p != null) expandPath(p); }
    public void collapseRow(int row) { TreePath p = getPathForRow(row); if (p != null) collapsePath(p); }
    public void scrollPathToVisible(TreePath p) {
        if (p.getParentPath() != null) expandPath(p.getParentPath());
        int row = getRowForPath(p);
        if (row >= 0 && getParent() instanceof JScrollPane) ((JScrollPane) getParent()).reveal(row * getRowHeight(), getRowHeight());
    }

    private int indent(TreePath p) { return (p.getPathCount() - (rootVisible ? 1 : 2)) * 18 + 4; }
    public Dimension getPreferredSize() {
        if (isPreferredSizeSet()) return super.getPreferredSize();
        ArrayList<TreePath> all = rows();
        int w = 80;
        for (TreePath p : all) w = Math.max(w, indent(p) + 22 + widthOf(String.valueOf(p.getLastPathComponent())));
        return new Dimension(w, getRowHeight() * Math.max(1, all.size()));
    }
    private void toggle(TreePath p) {
        if (model.isLeaf(p.getLastPathComponent())) return;
        if (isExpanded(p)) collapsePath(p);
        else expandPath(p);
    }
    protected void grabbed(int x, int y, int clicks) {
        TreePath p = getPathForRow(y / getRowHeight());
        if (p == null) return;
        if (x >= indent(p) && x < indent(p) + 14) toggle(p);
        else {
            setSelectionPath(p);
            if (clicks == 2) toggle(p);
        }
        repaint();
    }
    protected void keyed(int code, char c) {
        ArrayList<TreePath> all = rows();
        int at = selected == null ? -1 : all.indexOf(selected);
        if (code == KeyEvent.VK_UP && at > 0) setSelectionPath(all.get(at - 1));
        else if (code == KeyEvent.VK_DOWN && at + 1 < all.size()) setSelectionPath(all.get(at + 1));
        else if (code == KeyEvent.VK_RIGHT && selected != null) expandPath(selected);
        else if (code == KeyEvent.VK_LEFT && selected != null) {
            if (isExpanded(selected) && !model.isLeaf(selected.getLastPathComponent())) collapsePath(selected);
            else if (selected.getParentPath() != null) setSelectionPath(selected.getParentPath());
        } else return;
        if (selected != null) scrollPathToVisible(selected);
        repaint();
    }
    protected void paintComponent(Graphics g) {
        int h = getRowHeight();
        g.setColor(getBackground());
        g.fillRect(0, 0, getWidth(), getHeight());
        FontMetrics m = g.getFontMetrics(used());
        g.setFont(used());
        ArrayList<TreePath> all = rows();
        for (int r = 0; r < all.size(); r++) {
            TreePath p = all.get(r);
            Object node = p.getLastPathComponent();
            String text = String.valueOf(node);
            int x = indent(p), mid = r * h + h / 2;
            if (!model.isLeaf(node)) {
                g.setColor(Color.gray);
                if (isExpanded(p)) g.fillPolygon(new int[] {x + 2, x + 10, x + 6}, new int[] {mid - 2, mid - 2, mid + 3}, 3);
                else g.fillPolygon(new int[] {x + 4, x + 9, x + 4}, new int[] {mid - 4, mid, mid + 4}, 3);
            }
            boolean chosen = p.equals(selected);
            if (chosen) {
                g.setColor(new Color(57, 105, 210));
                g.fillRect(x + 16, r * h, m.stringWidth(text) + 6, h);
            }
            g.setColor(chosen ? Color.white : getForeground());
            g.drawString(text, x + 19, r * h + (h + m.getAscent() - m.getDescent()) / 2);
        }
    }
}
