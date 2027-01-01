package java.net;
public class UnknownHostException extends java.io.IOException {
    public UnknownHostException() {}
    public UnknownHostException(String m) { super(m); }
    public UnknownHostException(String m, Throwable c) { super(m, c); }
    public UnknownHostException(Throwable c) { super(c); }
}
