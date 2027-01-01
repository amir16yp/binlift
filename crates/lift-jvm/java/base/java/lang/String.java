package java.lang;
public final class String implements CharSequence, Comparable<String>, java.io.Serializable {
    private final char[] value;
    private int hash;
    public String() { value = new char[0]; }
    public String(String s) { value = s.value; }
    public String(char[] c) { this(c, 0, c.length); }
    public String(char[] c, int from, int count) {
        value = new char[count];
        System.arraycopy(c, from, value, 0, count);
    }
    public int length() { return value.length; }
    public boolean isEmpty() { return value.length == 0; }
    public char charAt(int i) {
        if (i < 0 || i >= value.length) throw new StringIndexOutOfBoundsException("index " + i);
        return value[i];
    }
    public boolean equals(Object o) {
        if (this == o) return true;
        if (!(o instanceof String)) return false;
        char[] b = ((String) o).value;
        if (b.length != value.length) return false;
        for (int i = 0; i < b.length; i++) if (b[i] != value[i]) return false;
        return true;
    }
    public boolean equalsIgnoreCase(String o) { return o != null && toLowerCase().equals(o.toLowerCase()); }
    public int hashCode() {
        int h = hash;
        if (h == 0) { for (char c : value) h = 31 * h + c; hash = h; }
        return h;
    }
    public int compareTo(String o) {
        int n = Math.min(value.length, o.value.length);
        for (int i = 0; i < n; i++) if (value[i] != o.value[i]) return value[i] - o.value[i];
        return value.length - o.value.length;
    }
    public int indexOf(int c) { return indexOf(c, 0); }
    public int indexOf(int c, int from) {
        for (int i = Math.max(from, 0); i < value.length; i++) if (value[i] == c) return i;
        return -1;
    }
    public int lastIndexOf(int c) {
        for (int i = value.length - 1; i >= 0; i--) if (value[i] == c) return i;
        return -1;
    }
    public int indexOf(String s) { return indexOf(s, 0); }
    public int indexOf(String s, int from) {
        for (int i = Math.max(from, 0); i + s.value.length <= value.length; i++) {
            int k = 0;
            while (k < s.value.length && value[i + k] == s.value[k]) k++;
            if (k == s.value.length) return i;
        }
        return -1;
    }
    public boolean contains(CharSequence s) { return indexOf(s.toString()) >= 0; }
    public boolean startsWith(String s) { return indexOf(s) == 0; }
    public boolean endsWith(String s) { return length() >= s.length() && substring(length() - s.length()).equals(s); }
    public String substring(int from) { return substring(from, value.length); }
    public String substring(int from, int to) {
        if (from < 0 || to > value.length || from > to) throw new StringIndexOutOfBoundsException(from + ".." + to);
        return new String(value, from, to - from);
    }
    public CharSequence subSequence(int from, int to) { return substring(from, to); }
    public String concat(String s) { return new StringBuilder(this).append(s).toString(); }
    public String trim() {
        int a = 0, b = value.length;
        while (a < b && value[a] <= ' ') a++;
        while (b > a && value[b - 1] <= ' ') b--;
        return substring(a, b);
    }
    public String toUpperCase() {
        char[] c = toCharArray();
        for (int i = 0; i < c.length; i++) c[i] = Character.toUpperCase(c[i]);
        return new String(c);
    }
    public String toLowerCase() {
        char[] c = toCharArray();
        for (int i = 0; i < c.length; i++) c[i] = Character.toLowerCase(c[i]);
        return new String(c);
    }
    public String replace(char from, char to) {
        char[] c = toCharArray();
        for (int i = 0; i < c.length; i++) if (c[i] == from) c[i] = to;
        return new String(c);
    }
    public String repeat(int n) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < n; i++) b.append(this);
        return b.toString();
    }
    public char[] toCharArray() {
        char[] c = new char[value.length];
        System.arraycopy(value, 0, c, 0, c.length);
        return c;
    }
    public String toString() { return this; }
    public String(byte[] b) { this(b, 0, b.length); }
    public String(byte[] b, String charset) { this(b, 0, b.length); }
    public String(byte[] b, java.nio.charset.Charset charset) { this(b, 0, b.length); }
    public String(byte[] b, int off, int len) { value = decode(b, off, len); }
    public String(StringBuilder b) { this(b.toString()); }
    private static char[] decode(byte[] b, int off, int len) {
        char[] out = new char[len];
        int n = 0;
        for (int i = off; i < off + len;) {
            int c = b[i++] & 255;
            if (c >= 128) {
                int more = c >= 0xf0 ? 3 : c >= 0xe0 ? 2 : 1;
                c &= 0x3f >> more;
                for (int k = 0; k < more && i < off + len; k++) c = c << 6 | (b[i++] & 63);
            }
            if (c >= 0x10000) { out[n++] = (char) (0xd800 | ((c - 0x10000) >> 10)); c = 0xdc00 | (c & 1023); }
            out[n++] = (char) c;
        }
        char[] fit = new char[n];
        System.arraycopy(out, 0, fit, 0, n);
        return fit;
    }
    public byte[] getBytes() {
        java.io.ByteArrayOutputStream o = new java.io.ByteArrayOutputStream(value.length);
        for (int i = 0; i < value.length; i++) {
            int c = value[i];
            if (c >= 0xd800 && c < 0xdc00 && i + 1 < value.length) c = 0x10000 + ((c - 0xd800) << 10) + (value[++i] - 0xdc00);
            if (c < 128) o.write(c);
            else if (c < 0x800) { o.write(0xc0 | c >> 6); o.write(0x80 | c & 63); }
            else if (c < 0x10000) { o.write(0xe0 | c >> 12); o.write(0x80 | c >> 6 & 63); o.write(0x80 | c & 63); }
            else { o.write(0xf0 | c >> 18); o.write(0x80 | c >> 12 & 63); o.write(0x80 | c >> 6 & 63); o.write(0x80 | c & 63); }
        }
        return o.toByteArray();
    }
    public byte[] getBytes(String charset) { return getBytes(); }
    public byte[] getBytes(java.nio.charset.Charset charset) { return getBytes(); }
    public boolean matches(String regex) { return java.util.regex.Pattern.matches(regex, this); }
    public String replaceAll(String regex, String with) { return java.util.regex.Pattern.compile(regex).matcher(this).replaceAll(with); }
    public String replaceFirst(String regex, String with) { return java.util.regex.Pattern.compile(regex).matcher(this).replaceFirst(with); }
    public String replace(CharSequence from, CharSequence to) {
        String f = from.toString(), t = to.toString();
        if (f.isEmpty()) return this;
        StringBuilder b = new StringBuilder();
        int at = 0, next;
        while ((next = indexOf(f, at)) >= 0) { b.append(substring(at, next)).append(t); at = next + f.length(); }
        return at == 0 ? this : b.append(substring(at)).toString();
    }
    public String[] split(String regex) { return java.util.regex.Pattern.compile(regex).split(this, 0); }
    public String[] split(String regex, int limit) { return java.util.regex.Pattern.compile(regex).split(this, limit); }
    public static String join(CharSequence by, CharSequence... parts) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < parts.length; i++) { if (i > 0) b.append(by); b.append(parts[i]); }
        return b.toString();
    }
    public static String join(CharSequence by, Iterable<? extends CharSequence> parts) {
        StringBuilder b = new StringBuilder();
        boolean first = true;
        for (CharSequence p : parts) { if (!first) b.append(by); first = false; b.append(p); }
        return b.toString();
    }
    public int compareToIgnoreCase(String o) { return toLowerCase().compareTo(o.toLowerCase()); }
    public boolean isBlank() { return trim().isEmpty(); }
    public String strip() { return trim(); }
    public String stripLeading() { int a = 0; while (a < value.length && value[a] <= ' ') a++; return substring(a); }
    public String stripTrailing() { int b = value.length; while (b > 0 && value[b - 1] <= ' ') b--; return substring(0, b); }
    public boolean startsWith(String s, int from) { return from >= 0 && from + s.length() <= value.length && substring(from, from + s.length()).equals(s); }
    public int lastIndexOf(String s) { for (int i = value.length - s.length(); i >= 0; i--) if (startsWith(s, i)) return i; return -1; }
    public int lastIndexOf(int c, int from) { for (int i = Math.min(from, value.length - 1); i >= 0; i--) if (value[i] == c) return i; return -1; }
    public boolean regionMatches(boolean fold, int at, String o, int from, int n) {
        if (at < 0 || from < 0 || at + n > value.length || from + n > o.length()) return false;
        String a = substring(at, at + n), b = o.substring(from, from + n);
        return fold ? a.equalsIgnoreCase(b) : a.equals(b);
    }
    public boolean regionMatches(int at, String o, int from, int n) { return regionMatches(false, at, o, from, n); }
    public int codePointAt(int i) {
        char c = charAt(i);
        return c >= 0xd800 && c < 0xdc00 && i + 1 < value.length ? 0x10000 + ((c - 0xd800) << 10) + (value[i + 1] - 0xdc00) : c;
    }
    public java.util.stream.IntStream chars() { return java.util.stream.IntStream.range(0, value.length).map(i -> value[i]); }
    public java.util.stream.Stream<String> lines() { return java.util.Arrays.stream(split("\r?\n")); }
    public String formatted(Object... a) { return format(this, a); }
    public String intern() { return Pool.of(this); }
    public void getChars(int from, int to, char[] into, int at) { System.arraycopy(value, from, into, at, to - from); }
    public static String copyValueOf(char[] c) { return new String(c); }
    public static String valueOf(char[] c, int off, int n) { return new String(c, off, n); }
    public static String valueOf(Object o) { return o == null ? "null" : o.toString(); }
    public static String valueOf(int v) { return Integer.toString(v); }
    public static String valueOf(long v) { return Long.toString(v); }
    public static String valueOf(char v) { return new String(new char[] {v}); }
    public static String valueOf(boolean v) { return v ? "true" : "false"; }
    public static String valueOf(float v) { return Float.toString(v); }
    public static String valueOf(double v) { return Double.toString(v); }
    public static String valueOf(char[] v) { return new String(v); }
    public static String format(String f, Object... args) { return new java.util.Formatter().format(f, args).toString(); }
    public static String format(java.util.Locale l, String f, Object... args) { return format(f, args); }
    /* One locale's rules serve for all of them. */
    public String toUpperCase(java.util.Locale l) { return toUpperCase(); }
    public String toLowerCase(java.util.Locale l) { return toLowerCase(); }
    public static final java.util.Comparator<String> CASE_INSENSITIVE_ORDER = new java.util.Comparator<String>() {
        public int compare(String a, String b) { return a.compareToIgnoreCase(b); }
    };
    public String(byte[] b, int off, int len, String charset) { this(b, off, len); }
    public String(byte[] b, int off, int len, java.nio.charset.Charset charset) { this(b, off, len); }
}
