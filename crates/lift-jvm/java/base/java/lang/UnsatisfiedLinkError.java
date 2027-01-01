package java.lang;
public class UnsatisfiedLinkError extends Error {
    public UnsatisfiedLinkError() {}
    public UnsatisfiedLinkError(String m) { super(m); }
    public UnsatisfiedLinkError(String m, Throwable c) { super(m, c); }
    public UnsatisfiedLinkError(Throwable c) { super(c); }
}
