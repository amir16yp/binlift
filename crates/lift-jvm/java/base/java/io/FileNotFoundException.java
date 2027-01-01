package java.io;
public class FileNotFoundException extends IOException {
    public FileNotFoundException() {}
    public FileNotFoundException(String m) { super(m); }
    public FileNotFoundException(String m, Throwable c) { super(m, c); }
    public FileNotFoundException(Throwable c) { super(c); }
}
