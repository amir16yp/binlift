package javax.swing.tree;
public interface TreeModel {
    Object getRoot();
    Object getChild(Object parent, int i);
    int getChildCount(Object parent);
    boolean isLeaf(Object node);
    int getIndexOfChild(Object parent, Object child);
}
