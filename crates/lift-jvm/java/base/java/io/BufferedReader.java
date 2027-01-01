package java.io;
public class BufferedReader extends Reader {
    private final Reader in;
    private int pushed = -2;
    public BufferedReader(Reader in) { this.in = in; }
    public BufferedReader(Reader in, int n) { this.in = in; }
    public int read() throws IOException { if (pushed != -2) { int c = pushed; pushed = -2; return c; } return in.read(); }
    public int read(char[] c, int off, int len) throws IOException {
        int n = 0;
        while (n < len) { int v = read(); if (v < 0) break; c[off + n++] = (char) v; if (!in.ready()) break; }
        return n == 0 && len > 0 ? -1 : n;
    }
    public String readLine() throws IOException {
        int c = read();
        if (c == '\n' && skipNewline) { c = read(); }
        skipNewline = false;
        if (c < 0) return null;
        StringBuilder b = new StringBuilder();
        while (c >= 0 && c != '\n' && c != '\r') { b.append((char) c); c = read(); }
        if (c == '\r') skipNewline = true;
        return b.toString();
    }
    private boolean skipNewline;
    public java.util.stream.Stream<String> lines() {
        java.util.ArrayList<String> all = new java.util.ArrayList<>();
        try { for (String l; (l = readLine()) != null;) all.add(l); }
        catch (IOException e) { throw new UncheckedIOException(e); }
        return all.stream();
    }
    public void close() throws IOException { in.close(); }
}
