package javax.swing.tree;
public interface TreeSelectionModel {
    int SINGLE_TREE_SELECTION = 1, CONTIGUOUS_TREE_SELECTION = 2, DISCONTIGUOUS_TREE_SELECTION = 4;
    void setSelectionMode(int mode);
    TreePath getSelectionPath();
}
