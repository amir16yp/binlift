package java.io;
public class FileReader extends InputStreamReader {
    public FileReader(String p) throws FileNotFoundException { super(new FileInputStream(p)); }
    public FileReader(File f) throws FileNotFoundException { super(new FileInputStream(f)); }
}
