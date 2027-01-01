package java.net;
/** A name is not looked up here: the host does that as it connects. */
public class InetAddress implements java.io.Serializable {
    private final String name;
    InetAddress(String name) { this.name = name; }
    public static InetAddress getByName(String host) throws UnknownHostException {
        return new InetAddress(host == null || host.isEmpty() ? "localhost" : host);
    }
    public static InetAddress getLocalHost() throws UnknownHostException { return new InetAddress("localhost"); }
    public static InetAddress getLoopbackAddress() { return new InetAddress("localhost"); }
    public boolean isLoopbackAddress() { return name.equals("localhost") || name.startsWith("127.") || name.equals("::1"); }
    public String getHostName() { return name; }
    public String getCanonicalHostName() { return name; }
    public String getHostAddress() { return name.equals("localhost") ? "127.0.0.1" : name; }
    public String toString() { return name + "/" + getHostAddress(); }
}
