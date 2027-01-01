package java.util.zip;
public class ZipEntry {
    private final String name;
    long size = -1;
    public ZipEntry(String name) { this.name = name; }
    public String getName() { return name; }
    public long getSize() { return size; }
    public boolean isDirectory() { return name.endsWith("/"); }
    public String toString() { return name; }
}
