package java.io;
public abstract class InputStream implements Closeable {
    public abstract int read() throws IOException;
    public int read(byte[] b) throws IOException { return read(b, 0, b.length); }
    public int read(byte[] b, int off, int len) throws IOException {
        if (len == 0) return 0;
        int c = read();
        if (c < 0) return -1;
        b[off] = (byte) c;
        int n = 1;
        for (; n < len && available() > 0; n++) { c = read(); if (c < 0) break; b[off + n] = (byte) c; }
        return n;
    }
    public byte[] readAllBytes() throws IOException {
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        transferTo(out);
        return out.toByteArray();
    }
    public int readNBytes(byte[] b, int off, int len) throws IOException {
        int n = 0;
        while (n < len) { int got = read(b, off + n, len - n); if (got < 0) break; n += got; }
        return n;
    }
    public long transferTo(OutputStream out) throws IOException {
        byte[] b = new byte[4096];
        long all = 0;
        for (int n; (n = read(b, 0, b.length)) >= 0;) { out.write(b, 0, n); all += n; }
        return all;
    }
    public long skip(long n) throws IOException { long k = 0; while (k < n && read() >= 0) k++; return k; }
    public int available() throws IOException { return 0; }
    public void close() throws IOException {}
    public boolean markSupported() { return false; }
    public void mark(int limit) {}
    public void reset() throws IOException { throw new IOException("mark is not supported"); }
}
