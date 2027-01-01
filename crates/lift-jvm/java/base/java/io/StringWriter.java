package java.io;
public class StringWriter extends Writer {
    private final StringBuilder b = new StringBuilder();
    public StringWriter() {}
    public StringWriter(int size) {}
    public void write(char[] c, int off, int len) { for (int i = 0; i < len; i++) b.append(c[off + i]); }
    public String toString() { return b.toString(); }
    public StringBuffer getBuffer() { return new StringBuffer(b.toString()); }
}
