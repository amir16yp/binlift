package java.nio.charset;
/** Text is always UTF-8. */
public class Charset {
    private final String name;
    protected Charset(String n) { name = n; }
    public static Charset forName(String n) { return new Charset(n); }
    public static Charset defaultCharset() { return StandardCharsets.UTF_8; }
    public String name() { return name; }
    public String toString() { return name; }
}
