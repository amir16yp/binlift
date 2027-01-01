package java.lang;
public class ClassLoader {
    private static final ClassLoader SYSTEM = new ClassLoader();
    public static ClassLoader getSystemClassLoader() { return SYSTEM; }
    public java.net.URL getResource(String n) {
        byte[] b = Class.find(n);
        return b == null ? null : new java.net.URL("resource:/" + n, b);
    }
    public java.io.InputStream getResourceAsStream(String n) {
        byte[] b = Class.find(n);
        return b == null ? null : new java.io.ByteArrayInputStream(b);
    }
    public static java.net.URL getSystemResource(String n) { return SYSTEM.getResource(n); }
    public static java.io.InputStream getSystemResourceAsStream(String n) { return SYSTEM.getResourceAsStream(n); }
    public Class<?> loadClass(String n) throws ClassNotFoundException { return Class.forName(n); }
    public java.util.Enumeration<java.net.URL> getResources(String n) {
        java.net.URL u = getResource(n);
        return java.util.Collections.enumeration(u == null ? java.util.Collections.<java.net.URL>emptyList() : java.util.Collections.singletonList(u));
    }
    public static java.util.Enumeration<java.net.URL> getSystemResources(String n) { return SYSTEM.getResources(n); }
}
