package javax.swing.tree;
public interface TreeNode {
    TreeNode getChildAt(int i);
    int getChildCount();
    TreeNode getParent();
    int getIndex(TreeNode child);
    boolean getAllowsChildren();
    boolean isLeaf();
    java.util.Enumeration<? extends TreeNode> children();
}
