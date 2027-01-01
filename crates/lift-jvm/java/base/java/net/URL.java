package java.net;
public final class URL {
    private final String url;
    private final byte[] held;
    public URL(String u) throws MalformedURLException {
        if (u.indexOf(':') < 0) throw new MalformedURLException("no protocol: " + u);
        url = u;
        held = null;
    }
    public URL(String u, byte[] resource) { url = u; held = resource; }
    public java.io.InputStream openStream() throws java.io.IOException {
        if (held != null) return new java.io.ByteArrayInputStream(held);
        if (url.startsWith("file:")) return new java.io.FileInputStream(url.substring(5));
        byte[] b = Host.fetch(url);
        if (b == null) throw new java.io.IOException("cannot get " + url);
        return new java.io.ByteArrayInputStream(b);
    }
    public URLConnection openConnection() throws java.io.IOException { return new HttpURLConnection(this); }
    public URI toURI() throws URISyntaxException { return new URI(url); }
    public String toString() { return url; }
    public String toExternalForm() { return url; }
    public String getFile() { return getPath(); }
    public String getPath() {
        int at = url.indexOf(':') + 1;
        if (url.startsWith("//", at)) at = url.indexOf('/', at + 2);
        return at < 0 ? "" : url.substring(at);
    }
}
