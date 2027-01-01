package javax.swing.tree;
public class DefaultTreeModel implements TreeModel {
    private TreeNode root;
    private final java.util.ArrayList<Runnable> watchers = new java.util.ArrayList<>();
    public DefaultTreeModel(TreeNode root) { this.root = root; }
    public Object getRoot() { return root; }
    public void setRoot(TreeNode r) { root = r; changed(); }
    public Object getChild(Object p, int i) { return ((TreeNode) p).getChildAt(i); }
    public int getChildCount(Object p) { return ((TreeNode) p).getChildCount(); }
    public boolean isLeaf(Object n) { return ((TreeNode) n).isLeaf(); }
    public int getIndexOfChild(Object p, Object c) { return p == null || c == null ? -1 : ((TreeNode) p).getIndex((TreeNode) c); }
    public void insertNodeInto(MutableTreeNode child, MutableTreeNode parent, int i) { parent.insert(child, i); changed(); }
    public void removeNodeFromParent(MutableTreeNode node) { ((MutableTreeNode) node.getParent()).remove(node); changed(); }
    public void reload() { changed(); }
    public void reload(TreeNode n) { changed(); }
    public void nodeChanged(TreeNode n) { changed(); }
    public void nodeStructureChanged(TreeNode n) { changed(); }
    /** What a tree does to draw itself again. */
    public void watch(Runnable r) { watchers.add(r); }
    private void changed() { for (Runnable r : watchers) r.run(); }
}
