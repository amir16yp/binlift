package java.io;
public class EOFException extends IOException {
    public EOFException() {}
    public EOFException(String m) { super(m); }
    public EOFException(String m, Throwable c) { super(m, c); }
    public EOFException(Throwable c) { super(c); }
}
