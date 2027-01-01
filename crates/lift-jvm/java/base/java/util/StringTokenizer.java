package java.util;
public class StringTokenizer {
    private final String s, by;
    private int at;
    public StringTokenizer(String s) { this(s, " \t\n\r\f"); }
    public StringTokenizer(String s, String by) { this.s = s; this.by = by; }
    private void skip() { while (at < s.length() && by.indexOf(s.charAt(at)) >= 0) at++; }
    public boolean hasMoreTokens() { skip(); return at < s.length(); }
    public String nextToken() {
        if (!hasMoreTokens()) throw new NoSuchElementException();
        int from = at;
        while (at < s.length() && by.indexOf(s.charAt(at)) < 0) at++;
        return s.substring(from, at);
    }
    public int countTokens() { int keep = at, n = 0; while (hasMoreTokens()) { nextToken(); n++; } at = keep; return n; }
}
