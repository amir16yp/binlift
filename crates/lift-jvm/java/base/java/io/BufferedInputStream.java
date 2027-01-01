package java.io;
/** Every stream is read whole or from memory, so nothing more is kept here, but for marks. */
public class BufferedInputStream extends FilterInputStream {
    private byte[] kept;
    private int used, at;
    public BufferedInputStream(InputStream in) { super(in); }
    public BufferedInputStream(InputStream in, int n) { super(in); }
    public boolean markSupported() { return true; }
    public void mark(int limit) {
        byte[] b = new byte[Math.max(limit, used - at)];
        int left = used - at;
        if (left > 0) System.arraycopy(kept, at, b, 0, left);
        kept = b;
        used = left;
        at = 0;
    }
    public void reset() throws IOException { if (kept == null) throw new IOException("no mark"); at = 0; }
    public int read() throws IOException {
        if (at < used) return kept[at++] & 255;
        int c = in.read();
        if (c >= 0 && kept != null) {
            if (used < kept.length) { kept[used++] = (byte) c; at = used; } else kept = null;
        }
        return c;
    }
    public int read(byte[] b, int off, int len) throws IOException {
        if (kept == null) return in.read(b, off, len);
        int n = 0;
        while (n < len) { int c = read(); if (c < 0) break; b[off + n++] = (byte) c; }
        return n == 0 && len > 0 ? -1 : n;
    }
    public int available() throws IOException { return used - at + in.available(); }
}
