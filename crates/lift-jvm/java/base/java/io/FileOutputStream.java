package java.io;
/** What is written goes to the file when the stream is flushed or closed. */
public class FileOutputStream extends OutputStream {
    private final String path;
    private final ByteArrayOutputStream kept = new ByteArrayOutputStream();
    private boolean append;
    public FileOutputStream(String path) throws FileNotFoundException { this(path, false); }
    public FileOutputStream(File f) throws FileNotFoundException { this(f.getPath(), false); }
    public FileOutputStream(File f, boolean append) throws FileNotFoundException { this(f.getPath(), append); }
    public FileOutputStream(String path, boolean append) throws FileNotFoundException {
        this.path = path;
        if (!Host.write(path, new byte[0], 0, append)) throw new FileNotFoundException(path);
    }
    public void write(int b) { kept.write(b); }
    public void write(byte[] b, int off, int len) { kept.write(b, off, len); }
    public void flush() throws IOException {
        if (kept.size() == 0) return;
        if (!Host.write(path, kept.toByteArray(), kept.size(), true)) throw new IOException("cannot write " + path);
        kept.reset();
    }
    public void close() throws IOException { flush(); }
}
