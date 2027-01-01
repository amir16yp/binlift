package java.net;
public abstract class URLConnection {
    protected final URL url;
    URLConnection(URL u) { url = u; }
    public java.io.InputStream getInputStream() throws java.io.IOException { return url.openStream(); }
    public void setConnectTimeout(int ms) {}
    public void setReadTimeout(int ms) {}
    public void setRequestProperty(String k, String v) {}
    public void connect() throws java.io.IOException {}
}
