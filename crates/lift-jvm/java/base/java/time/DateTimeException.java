package java.time;
public class DateTimeException extends RuntimeException {
    public DateTimeException(String m) { super(m); }
    public DateTimeException(String m, Throwable cause) { super(m, cause); }
}
