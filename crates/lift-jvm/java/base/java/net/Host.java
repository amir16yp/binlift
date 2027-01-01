package java.net;
/** Calls that would block give -2, and are made again after the others had a turn. */
final class Host {
    static native int connect(String host, int port);
    static native int listen(int port);
    static native int accept(int fd);
    static native int receive(int fd, byte[] into, int off, int len);
    static native int send(int fd, byte[] from, int off, int len);
    static native void close(int fd);
    static native byte[] fetch(String url);
}
