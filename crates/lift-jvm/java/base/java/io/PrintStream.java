package java.io;
public class PrintStream extends FilterOutputStream {
    /* 1 or 2 for the console, else 0. */
    private final int fd;
    public PrintStream(int fd) { super(null); this.fd = fd; }
    public PrintStream(OutputStream o) { super(o); fd = 0; }
    public PrintStream(OutputStream o, boolean flushes) { this(o); }
    public PrintStream(String path) throws FileNotFoundException { this(new FileOutputStream(path)); }
    public PrintStream(File f) throws FileNotFoundException { this(new FileOutputStream(f)); }
    private static native void console(int fd, String s);
    public void print(String s) {
        if (fd != 0) console(fd, String.valueOf(s));
        else try { out.write(String.valueOf(s).getBytes()); } catch (IOException e) {}
    }
    public void write(int b) { write(new byte[] {(byte) b}, 0, 1); }
    public void write(byte[] b, int off, int len) {
        if (fd != 0) console(fd, new String(b, off, len));
        else try { out.write(b, off, len); } catch (IOException e) {}
    }
    public void println() { print("\n"); }
    public void println(String s) { print(String.valueOf(s) + "\n"); }
    public void print(Object v) { print(String.valueOf(v)); }
    public void println(Object v) { println(String.valueOf(v)); }
    public void print(int v) { print(String.valueOf(v)); }
    public void println(int v) { println(String.valueOf(v)); }
    public void print(long v) { print(String.valueOf(v)); }
    public void println(long v) { println(String.valueOf(v)); }
    public void print(char v) { print(String.valueOf(v)); }
    public void println(char v) { println(String.valueOf(v)); }
    public void print(float v) { print(String.valueOf(v)); }
    public void println(float v) { println(String.valueOf(v)); }
    public void print(double v) { print(String.valueOf(v)); }
    public void println(double v) { println(String.valueOf(v)); }
    public void print(boolean v) { print(String.valueOf(v)); }
    public void println(boolean v) { println(String.valueOf(v)); }
    public void print(char[] v) { print(new String(v)); }
    public void println(char[] v) { println(new String(v)); }
    public PrintStream printf(String f, Object... a) { print(String.format(f, a)); return this; }
    public PrintStream format(String f, Object... a) { return printf(f, a); }
    public void flush() { if (fd == 0) try { out.flush(); } catch (IOException e) {} }
    public void close() { if (fd == 0) try { out.close(); } catch (IOException e) {} }
}
