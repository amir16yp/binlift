package java.io;
public class BufferedOutputStream extends FilterOutputStream {
    public BufferedOutputStream(OutputStream o) { super(o); }
    public BufferedOutputStream(OutputStream o, int n) { super(o); }
}
