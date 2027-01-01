package java.util;
import java.io.*;
/** Words and lines of a stream or string. */
public class Scanner implements Closeable, Iterator<String> {
    private final Reader in;
    private int held = -2;
    private String word;
    public Scanner(InputStream s) { in = new InputStreamReader(s); }
    public Scanner(File f) throws FileNotFoundException { in = new InputStreamReader(new FileInputStream(f)); }
    public Scanner(String s) { in = new StringReader(s); }
    public Scanner(Reader r) { in = r; }
    public Scanner(java.nio.file.Path p) throws IOException { in = new InputStreamReader(new FileInputStream(p.toString())); }
    private int peek() {
        if (held == -2) try { held = in.read(); } catch (IOException e) { held = -1; }
        return held;
    }
    private int take() { int c = peek(); held = -2; return c; }
    private String look() {
        if (word != null) return word;
        while (peek() >= 0 && Character.isWhitespace((char) peek())) take();
        if (peek() < 0) return null;
        StringBuilder b = new StringBuilder();
        while (peek() >= 0 && !Character.isWhitespace((char) peek())) b.append((char) take());
        return word = b.toString();
    }
    public boolean hasNext() { return look() != null; }
    public String next() {
        String w = look();
        if (w == null) throw new NoSuchElementException();
        word = null;
        return w;
    }
    private String number() {
        String w = look();
        if (w == null) throw new NoSuchElementException();
        return w;
    }
    public boolean hasNextInt() { try { Integer.parseInt(number()); return true; } catch (RuntimeException e) { return false; } }
    public boolean hasNextLong() { try { Long.parseLong(number()); return true; } catch (RuntimeException e) { return false; } }
    public boolean hasNextDouble() { try { Double.parseDouble(number()); return true; } catch (RuntimeException e) { return false; } }
    public int nextInt() { try { int v = Integer.parseInt(number()); word = null; return v; } catch (NumberFormatException e) { throw new InputMismatchException(word); } }
    public long nextLong() { try { long v = Long.parseLong(number()); word = null; return v; } catch (NumberFormatException e) { throw new InputMismatchException(word); } }
    public double nextDouble() { try { double v = Double.parseDouble(number()); word = null; return v; } catch (NumberFormatException e) { throw new InputMismatchException(word); } }
    public boolean nextBoolean() { return Boolean.parseBoolean(next()); }
    public boolean hasNextLine() { return word != null || peek() >= 0; }
    public String nextLine() {
        if (!hasNextLine()) throw new NoSuchElementException("No line found");
        StringBuilder b = new StringBuilder();
        if (word != null) { b.append(word); word = null; }
        for (int c = take(); c >= 0 && c != '\n'; c = take()) if (c != '\r') b.append((char) c);
        return b.toString();
    }
    public void close() { try { in.close(); } catch (IOException e) {} }
    public Scanner(InputStream s, String charset) { this(s); }
}
