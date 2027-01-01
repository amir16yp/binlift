package javax.swing.tree;
public interface MutableTreeNode extends TreeNode {
    void insert(MutableTreeNode child, int i);
    void remove(int i);
    void remove(MutableTreeNode child);
    void setUserObject(Object o);
    void removeFromParent();
    void setParent(MutableTreeNode parent);
}
