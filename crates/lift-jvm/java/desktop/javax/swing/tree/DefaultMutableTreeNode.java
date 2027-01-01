package javax.swing.tree;
import java.util.ArrayList;
import java.util.Enumeration;
public class DefaultMutableTreeNode implements MutableTreeNode {
    private MutableTreeNode parent;
    private final ArrayList<TreeNode> kids = new ArrayList<>();
    private Object user;
    private final boolean allows;
    public DefaultMutableTreeNode() { this(null, true); }
    public DefaultMutableTreeNode(Object o) { this(o, true); }
    public DefaultMutableTreeNode(Object o, boolean allows) { user = o; this.allows = allows; }
    public Object getUserObject() { return user; }
    public void setUserObject(Object o) { user = o; }
    public TreeNode getParent() { return parent; }
    public void setParent(MutableTreeNode p) { parent = p; }
    public boolean getAllowsChildren() { return allows; }
    public int getChildCount() { return kids.size(); }
    public TreeNode getChildAt(int i) { return kids.get(i); }
    public int getIndex(TreeNode child) { return kids.indexOf(child); }
    public boolean isLeaf() { return kids.isEmpty(); }
    public boolean isRoot() { return parent == null; }
    public void add(MutableTreeNode child) {
        if (child.getParent() == this) remove(child);
        insert(child, kids.size());
    }
    public void insert(MutableTreeNode child, int i) {
        if (child.getParent() != null) ((MutableTreeNode) child.getParent()).remove(child);
        child.setParent(this);
        kids.add(i, child);
    }
    public void remove(int i) { ((MutableTreeNode) kids.remove(i)).setParent(null); }
    public void remove(MutableTreeNode child) { int i = kids.indexOf(child); if (i >= 0) remove(i); }
    public void removeAllChildren() { while (!kids.isEmpty()) remove(kids.size() - 1); }
    public void removeFromParent() { if (parent != null) parent.remove(this); }
    public int getLevel() { int n = 0; for (TreeNode p = parent; p != null; p = p.getParent()) n++; return n; }
    public TreeNode[] getPath() {
        TreeNode[] out = new TreeNode[getLevel() + 1];
        TreeNode at = this;
        for (int i = out.length - 1; i >= 0; i--, at = at.getParent()) out[i] = at;
        return out;
    }
    public Object[] getUserObjectPath() {
        TreeNode[] path = getPath();
        Object[] out = new Object[path.length];
        for (int i = 0; i < path.length; i++) out[i] = ((DefaultMutableTreeNode) path[i]).user;
        return out;
    }
    public Enumeration<TreeNode> children() { return enumerate(kids); }
    private static Enumeration<TreeNode> enumerate(ArrayList<TreeNode> all) {
        return new Enumeration<TreeNode>() {
            private int at;
            public boolean hasMoreElements() { return at < all.size(); }
            public TreeNode nextElement() { return all.get(at++); }
        };
    }
    private static void walk(TreeNode n, boolean after, ArrayList<TreeNode> out) {
        if (!after) out.add(n);
        for (int i = 0; i < n.getChildCount(); i++) walk(n.getChildAt(i), after, out);
        if (after) out.add(n);
    }
    public Enumeration<TreeNode> preorderEnumeration() { ArrayList<TreeNode> out = new ArrayList<>(); walk(this, false, out); return enumerate(out); }
    public Enumeration<TreeNode> depthFirstEnumeration() { ArrayList<TreeNode> out = new ArrayList<>(); walk(this, true, out); return enumerate(out); }
    public Enumeration<TreeNode> breadthFirstEnumeration() {
        ArrayList<TreeNode> out = new ArrayList<>();
        out.add(this);
        for (int i = 0; i < out.size(); i++) for (int k = 0; k < out.get(i).getChildCount(); k++) out.add(out.get(i).getChildAt(k));
        return enumerate(out);
    }
    public String toString() { return user == null ? "" : user.toString(); }
}
