package java.io;
public class ByteArrayInputStream extends InputStream {
    private final byte[] data;
    private int at, marked;
    private final int end;
    public ByteArrayInputStream(byte[] b) { data = b; end = b.length; }
    public ByteArrayInputStream(byte[] b, int off, int len) { data = b; at = marked = off; end = Math.min(off + len, b.length); }
    public int read() { return at < end ? data[at++] & 255 : -1; }
    public int read(byte[] b, int off, int len) {
        if (at >= end) return len == 0 ? 0 : -1;
        int n = Math.min(len, end - at);
        System.arraycopy(data, at, b, off, n);
        at += n;
        return n;
    }
    public long skip(long n) { int k = (int) Math.min(n, end - at); at += k; return k; }
    public int available() { return end - at; }
    public boolean markSupported() { return true; }
    public void mark(int limit) { marked = at; }
    public void reset() { at = marked; }
}
