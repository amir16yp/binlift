package java.io;
public class PrintWriter extends Writer {
    private final Writer out;
    private boolean flushes;
    public PrintWriter(Writer o) { out = o; }
    public PrintWriter(Writer o, boolean flushes) { out = o; this.flushes = flushes; }
    public PrintWriter(OutputStream o) { out = new OutputStreamWriter(o); }
    public PrintWriter(OutputStream o, boolean flushes) { out = new OutputStreamWriter(o); this.flushes = flushes; }
    public PrintWriter(String path) throws FileNotFoundException { out = new OutputStreamWriter(new FileOutputStream(path)); }
    public PrintWriter(File f) throws FileNotFoundException { out = new OutputStreamWriter(new FileOutputStream(f)); }
    public void write(char[] c, int off, int len) { try { out.write(c, off, len); } catch (IOException e) {} }
    public void write(String s) { try { out.write(s); } catch (IOException e) {} }
    public void print(String s) { write(String.valueOf(s)); }
    public void println() { print("\n"); if (flushes) flush(); }
    public void println(String s) { print(s); println(); }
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
    public PrintWriter printf(String f, Object... a) { print(String.format(f, a)); return this; }
    public PrintWriter format(String f, Object... a) { return printf(f, a); }
    public void flush() { try { out.flush(); } catch (IOException e) {} }
    public void close() { try { out.close(); } catch (IOException e) {} }
}
