package java.security;
public class CodeSource {
    private final java.net.URL location;
    public CodeSource(java.net.URL location) { this.location = location; }
    public java.net.URL getLocation() { return location; }
}
