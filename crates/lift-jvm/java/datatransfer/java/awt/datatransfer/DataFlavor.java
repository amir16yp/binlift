package java.awt.datatransfer;
public class DataFlavor {
    private final String mime;
    public DataFlavor(String mime, String name) { this.mime = mime; }
    public static final DataFlavor stringFlavor = new DataFlavor("text/plain", "Unicode String");
    public String getMimeType() { return mime; }
    public boolean equals(Object o) { return o instanceof DataFlavor && ((DataFlavor) o).mime.equals(mime); }
    public int hashCode() { return mime.hashCode(); }
}
