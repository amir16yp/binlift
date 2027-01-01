package java.io;
public class UncheckedIOException extends RuntimeException {
    public UncheckedIOException() {}
    public UncheckedIOException(String m) { super(m); }
    public UncheckedIOException(String m, Throwable c) { super(m, c); }
    public UncheckedIOException(Throwable c) { super(c); }
}
