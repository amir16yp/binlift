package java.io;
public class StringReader extends Reader {
    private final String s;
    private int at;
    public StringReader(String s) { this.s = s; }
    public int read() { return at < s.length() ? s.charAt(at++) : -1; }
    public int read(char[] c, int off, int len) {
        if (at >= s.length()) return -1;
        int n = Math.min(len, s.length() - at);
        for (int i = 0; i < n; i++) c[off + i] = s.charAt(at++);
        return n;
    }
}
