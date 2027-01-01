package java.io;
public class BufferedWriter extends Writer {
    private final Writer out;
    public BufferedWriter(Writer o) { out = o; }
    public BufferedWriter(Writer o, int n) { out = o; }
    public void write(char[] c, int off, int len) throws IOException { out.write(c, off, len); }
    public void newLine() throws IOException { write("\n"); }
    public void flush() throws IOException { out.flush(); }
    public void close() throws IOException { out.close(); }
}
