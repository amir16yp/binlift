package java.io;
/** Standard input. */
public final class Console extends InputStream {
    public int read() throws IOException { byte[] b = new byte[1]; return read(b, 0, 1) < 1 ? -1 : b[0] & 255; }
    public int read(byte[] b, int off, int len) throws IOException { return Host.stdin(b, off, len); }
}
