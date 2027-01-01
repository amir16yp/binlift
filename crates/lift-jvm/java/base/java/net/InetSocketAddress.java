package java.net;
public class InetSocketAddress extends SocketAddress {
    private final InetAddress address;
    private final int port;
    public InetSocketAddress(String host, int port) { this(new InetAddress(host), port); }
    public InetSocketAddress(InetAddress address, int port) { this.address = address; this.port = port; }
    public String getHostName() { return address.getHostName(); }
    public InetAddress getAddress() { return address; }
    public int getPort() { return port; }
    public String toString() { return address + ":" + port; }
    public InetSocketAddress(int port) { this(new InetAddress("0.0.0.0"), port); }
}
