package javax.swing.tree;
public class TreePath {
    private final Object[] path;
    public TreePath(Object[] path) { this.path = java.util.Arrays.copyOf(path, path.length); }
    public TreePath(Object one) { path = new Object[] {one}; }
    public Object[] getPath() { return java.util.Arrays.copyOf(path, path.length); }
    public Object getLastPathComponent() { return path[path.length - 1]; }
    public int getPathCount() { return path.length; }
    public Object getPathComponent(int i) { return path[i]; }
    public TreePath getParentPath() { return path.length == 1 ? null : new TreePath(java.util.Arrays.copyOf(path, path.length - 1)); }
    public TreePath pathByAddingChild(Object o) {
        Object[] more = java.util.Arrays.copyOf(path, path.length + 1);
        more[path.length] = o;
        return new TreePath(more);
    }
    public boolean equals(Object o) { return o instanceof TreePath && java.util.Arrays.equals(path, ((TreePath) o).path); }
    public int hashCode() { return getLastPathComponent().hashCode(); }
    public String toString() { return java.util.Arrays.toString(path); }
}
