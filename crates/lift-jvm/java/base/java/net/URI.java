package java.net;
public final class URI implements Comparable<URI>, java.io.Serializable {
    private final String text;
    public URI(String s) throws URISyntaxException {
        if (s.indexOf(' ') >= 0) throw new URISyntaxException(s, "Illegal character");
        text = s;
    }
    private URI(String s, boolean checked) { text = s; }
    public static URI create(String s) {
        try { return new URI(s); }
        catch (URISyntaxException e) { throw new IllegalArgumentException(e.getMessage()); }
    }
    public String getScheme() { int c = text.indexOf(':'), s = text.indexOf('/'); return c < 0 || s >= 0 && s < c ? null : text.substring(0, c); }
    public String getPath() {
        int at = getScheme() == null ? 0 : text.indexOf(':') + 1;
        if (text.startsWith("//", at)) { at = text.indexOf('/', at + 2); if (at < 0) return ""; }
        int end = at;
        while (end < text.length() && text.charAt(end) != '?' && text.charAt(end) != '#') end++;
        return text.substring(at, end);
    }
    public URL toURL() throws MalformedURLException { return new URL(text); }
    public String toString() { return text; }
    public boolean equals(Object o) { return o instanceof URI && ((URI) o).text.equals(text); }
    public int hashCode() { return text.hashCode(); }
    public int compareTo(URI o) { return text.compareTo(o.text); }
}
