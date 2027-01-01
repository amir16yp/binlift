package java.lang.reflect;
public class UndeclaredThrowableException extends RuntimeException {
    public UndeclaredThrowableException(Throwable t) { super(t); }
    public Throwable getUndeclaredThrowable() { return getCause(); }
}
