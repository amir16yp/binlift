package java.awt.datatransfer;
/** One that holds what it is given; the system's is a subclass in java.desktop. */
public class Clipboard {
    protected Transferable contents;
    protected ClipboardOwner owner;
    private final String name;
    public Clipboard(String name) { this.name = name; }
    public String getName() { return name; }
    public void setContents(Transferable t, ClipboardOwner o) {
        if (owner != null && owner != o) owner.lostOwnership(this, contents);
        contents = t;
        owner = o;
    }
    public Transferable getContents(Object requestor) { return contents; }
    public boolean isDataFlavorAvailable(DataFlavor f) {
        Transferable t = getContents(null);
        return t != null && t.isDataFlavorSupported(f);
    }
    public Object getData(DataFlavor f) throws UnsupportedFlavorException, java.io.IOException {
        Transferable t = getContents(null);
        if (t == null) throw new UnsupportedFlavorException(f);
        return t.getTransferData(f);
    }
}
