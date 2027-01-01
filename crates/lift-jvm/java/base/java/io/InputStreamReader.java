package java.io;
/** Reads UTF-8. */
public class InputStreamReader extends Reader {
    private final InputStream in;
    private int held = -1;
    public InputStreamReader(InputStream in) { this.in = in; }
    public InputStreamReader(InputStream in, String charset) { this.in = in; }
    public InputStreamReader(InputStream in, java.nio.charset.Charset charset) { this.in = in; }
    public int read() throws IOException {
        if (held >= 0) { int c = held; held = -1; return c; }
        int b = in.read();
        if (b < 128) return b;
        int more = b >= 0xf0 ? 3 : b >= 0xe0 ? 2 : 1;
        int c = b & (0x3f >> more);
        for (int i = 0; i < more; i++) c = c << 6 | (in.read() & 63);
        if (c >= 0x10000) { held = 0xdc00 | ((c - 0x10000) & 1023); return 0xd800 | ((c - 0x10000) >> 10); }
        return c;
    }
    public int read(char[] to, int off, int len) throws IOException {
        int n = 0;
        while (n < len) {
            if (n > 0 && held < 0 && in.available() == 0) break;
            int c = read();
            if (c < 0) break;
            to[off + n++] = (char) c;
        }
        return n == 0 && len > 0 ? -1 : n;
    }
    public void close() throws IOException { in.close(); }
}
