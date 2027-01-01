package java.security;
public class PrivilegedActionException extends Exception {
    public PrivilegedActionException(Exception e) { super(e); }
    public Exception getException() { return (Exception) getCause(); }
}
