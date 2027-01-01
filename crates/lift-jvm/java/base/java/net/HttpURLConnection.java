package java.net;
/** Reads with GET only. */
public class HttpURLConnection extends URLConnection {
    public static final int HTTP_OK = 200, HTTP_NOT_FOUND = 404;
    HttpURLConnection(URL u) { super(u); }
    public void setRequestMethod(String m) throws java.io.IOException { if (!m.equals("GET")) throw new java.io.IOException("only GET is supported"); }
    public int getResponseCode() throws java.io.IOException { url.openStream(); return 200; }
    public void disconnect() {}
}
