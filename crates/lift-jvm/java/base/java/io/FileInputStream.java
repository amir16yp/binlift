package java.io;
public class FileInputStream extends ByteArrayInputStream {
    public FileInputStream(String path) throws FileNotFoundException { super(File.contents(path)); }
    public FileInputStream(File f) throws FileNotFoundException { this(f.getPath()); }
}
