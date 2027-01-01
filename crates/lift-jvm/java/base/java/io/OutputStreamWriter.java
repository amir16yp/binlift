package java.io;
public class OutputStreamWriter extends Writer {
    private final OutputStream out;
    public OutputStreamWriter(OutputStream o) { out = o; }
    public OutputStreamWriter(OutputStream o, String charset) { out = o; }
    public OutputStreamWriter(OutputStream o, java.nio.charset.Charset charset) { out = o; }
    public void write(char[] c, int off, int len) throws IOException { out.write(new String(c, off, len).getBytes()); }
    public void flush() throws IOException { out.flush(); }
    public void close() throws IOException { out.close(); }
}
