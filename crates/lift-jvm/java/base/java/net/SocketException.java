package java.net;
public class SocketException extends java.io.IOException {
    public SocketException() {}
    public SocketException(String m) { super(m); }
    public SocketException(String m, Throwable c) { super(m, c); }
    public SocketException(Throwable c) { super(c); }
}
