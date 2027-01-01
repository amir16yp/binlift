package javax.swing.event;
public class TreeSelectionEvent extends java.util.EventObject {
    private final javax.swing.tree.TreePath path, old;
    public TreeSelectionEvent(Object source, javax.swing.tree.TreePath path, javax.swing.tree.TreePath old) { super(source); this.path = path; this.old = old; }
    public javax.swing.tree.TreePath getPath() { return path; }
    public javax.swing.tree.TreePath getNewLeadSelectionPath() { return path; }
    public javax.swing.tree.TreePath getOldLeadSelectionPath() { return old; }
}
