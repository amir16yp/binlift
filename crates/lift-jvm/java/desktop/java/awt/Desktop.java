package java.awt;
/** Nothing is handed to other programs, and that is what is reported. */
public class Desktop {
    public enum Action { OPEN, EDIT, PRINT, MAIL, BROWSE }
    private static final Desktop IT = new Desktop();
    public static boolean isDesktopSupported() { return false; }
    public static Desktop getDesktop() { return IT; }
    public boolean isSupported(Action a) { return false; }
    public void browse(java.net.URI uri) throws java.io.IOException { throw new UnsupportedOperationException("opening a browser is not supported"); }
}
