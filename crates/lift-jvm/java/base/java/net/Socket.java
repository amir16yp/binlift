package java.net;
public class Socket implements java.io.Closeable {
    int fd = -1;
    private boolean closed;
    private InetAddress to;
    private int port;
    public Socket() {}
    public void connect(SocketAddress a) throws java.io.IOException { connect(a, 0); }
    public void connect(SocketAddress a, int timeout) throws java.io.IOException {
        InetSocketAddress at = (InetSocketAddress) a;
        open(at.getHostName(), at.getPort());
    }
    private void open(String host, int number) throws java.io.IOException {
        int f = Host.connect(host, number);
        if (f < 0) throw new SocketException("cannot connect to " + host + ":" + number);
        fd = f;
        to = new InetAddress(host);
        port = number;
    }
    public InetAddress getInetAddress() { return to; }
    public int getPort() { return port; }
    public boolean isConnected() { return fd >= 0; }
    public Socket(String host, int port) throws java.io.IOException { open(host, port); }
    public java.io.InputStream getInputStream() {
        return new java.io.InputStream() {
            public int read() throws java.io.IOException { byte[] b = new byte[1]; return read(b, 0, 1) < 1 ? -1 : b[0] & 255; }
            public int read(byte[] b, int off, int len) throws java.io.IOException {
                int n;
                while ((n = Host.receive(fd, b, off, len)) == -2) pause();
                if (n < -1) throw new SocketException("cannot read from the socket");
                return n;
            }
        };
    }
    public java.io.OutputStream getOutputStream() {
        return new java.io.OutputStream() {
            public void write(int b) throws java.io.IOException { write(new byte[] {(byte) b}, 0, 1); }
            public void write(byte[] b, int off, int len) throws java.io.IOException {
                while (len > 0) {
                    int n = Host.send(fd, b, off, len);
                    if (n == -2) { pause(); continue; }
                    if (n < 0) throw new SocketException("cannot write to the socket");
                    off += n;
                    len -= n;
                }
            }
        };
    }
    static void pause() throws java.io.IOException {
        try { Thread.sleep(1); } catch (InterruptedException e) { throw new java.io.IOException("interrupted"); }
    }
    public void close() { if (!closed && fd >= 0) Host.close(fd); closed = true; }
    public boolean isClosed() { return closed; }
    public void setSoTimeout(int ms) {}
    public void setTcpNoDelay(boolean b) {}
}
