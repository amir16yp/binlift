package java.awt;
import java.awt.datatransfer.*;
/** Text goes to the system's clipboard and comes from it. */
class SystemClipboard extends Clipboard {
    static final SystemClipboard IT = new SystemClipboard();
    private SystemClipboard() { super("System"); }
    public void setContents(Transferable t, ClipboardOwner o) {
        super.setContents(t, o);
        try {
            if (t != null && t.isDataFlavorSupported(DataFlavor.stringFlavor)) Toolkit.clipboardPut((String) t.getTransferData(DataFlavor.stringFlavor));
        } catch (UnsupportedFlavorException | java.io.IOException e) {}
    }
    public Transferable getContents(Object requestor) {
        String s = Toolkit.clipboardGet();
        return s == null ? null : new StringSelection(s);
    }
}
