package java.lang;
public class NumberFormatException extends IllegalArgumentException {
    public NumberFormatException() {}
    public NumberFormatException(String m) { super(m); }
    public NumberFormatException(String m, Throwable c) { super(m, c); }
    public NumberFormatException(Throwable c) { super(c); }
}
