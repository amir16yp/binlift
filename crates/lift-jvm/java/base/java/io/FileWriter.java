package java.io;
public class FileWriter extends OutputStreamWriter {
    public FileWriter(String p) throws IOException { super(new FileOutputStream(p)); }
    public FileWriter(File f) throws IOException { super(new FileOutputStream(f)); }
    public FileWriter(String p, boolean append) throws IOException { super(new FileOutputStream(p, append)); }
    public FileWriter(File f, boolean append) throws IOException { super(new FileOutputStream(f, append)); }
}
