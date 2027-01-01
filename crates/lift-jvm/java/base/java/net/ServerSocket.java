package java.net;
public class ServerSocket implements java.io.Closeable {
    private final int fd;
    private volatile boolean closed;
    public ServerSocket(int port) throws java.io.IOException {
        fd = Host.listen(port);
        if (fd < 0) throw new SocketException("cannot listen on port " + port);
    }
    public ServerSocket(int port, int backlog, InetAddress at) throws java.io.IOException { this(port); }
    public Socket accept() throws java.io.IOException {
        while (true) {
            if (closed) throw new SocketException("Socket closed");
            int f = Host.accept(fd);
            if (f >= 0) { Socket s = new Socket(); s.fd = f; return s; }
            if (f != -2) throw new SocketException("cannot accept");
            Socket.pause();
        }
    }
    public void close() { if (!closed) Host.close(fd); closed = true; }
    public boolean isClosed() { return closed; }
}
