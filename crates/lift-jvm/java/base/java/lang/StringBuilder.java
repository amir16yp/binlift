package java.lang;
public final class StringBuilder implements CharSequence, Appendable, Comparable<StringBuilder> {
    private char[] value = new char[16];
    private int count;
    public StringBuilder() {}
    public StringBuilder(int capacity) { value = new char[Math.max(capacity, 1)]; }
    public StringBuilder(String s) { append(s); }
    private void room(int n) {
        if (count + n <= value.length) return;
        char[] grown = new char[Math.max(value.length * 2, count + n)];
        System.arraycopy(value, 0, grown, 0, count);
        value = grown;
    }
    public StringBuilder append(char c) { room(1); value[count++] = c; return this; }
    public StringBuilder append(String s) {
        if (s == null) s = "null";
        int n = s.length();
        room(n);
        for (int i = 0; i < n; i++) value[count++] = s.charAt(i);
        return this;
    }
    public StringBuilder append(Object o) { return append(String.valueOf(o)); }
    public StringBuilder append(CharSequence o) { return append(String.valueOf(o)); }
    public StringBuilder append(char[] c) { for (char x : c) append(x); return this; }
    public StringBuilder append(int v) { return append((long) v); }
    public StringBuilder append(long v) { return append(Long.toString(v)); }
    public StringBuilder append(float v) { return append(Float.toString(v)); }
    public StringBuilder append(double v) { return append(Double.toString(v)); }
    public StringBuilder append(boolean v) { return append(v ? "true" : "false"); }
    public int length() { return count; }
    public char charAt(int i) { if (i >= count) throw new StringIndexOutOfBoundsException("index " + i); return value[i]; }
    public void setCharAt(int i, char c) { if (i >= count) throw new StringIndexOutOfBoundsException("index " + i); value[i] = c; }
    public void setLength(int n) { room(Math.max(n - count, 0)); for (int i = count; i < n; i++) value[i] = 0; count = n; }
    public StringBuilder reverse() {
        for (int a = 0, b = count - 1; a < b; a++, b--) { char t = value[a]; value[a] = value[b]; value[b] = t; }
        return this;
    }
    public StringBuilder deleteCharAt(int i) {
        System.arraycopy(value, i + 1, value, i, count - i - 1);
        count--;
        return this;
    }
    public StringBuilder insert(int at, String s) {
        int n = s.length();
        room(n);
        System.arraycopy(value, at, value, at + n, count - at);
        for (int i = 0; i < n; i++) value[at + i] = s.charAt(i);
        count += n;
        return this;
    }
    public StringBuilder insert(int at, char c) { return insert(at, String.valueOf(c)); }
    public StringBuilder insert(int at, int v) { return insert(at, String.valueOf(v)); }
    public StringBuilder insert(int at, Object o) { return insert(at, String.valueOf(o)); }
    public StringBuilder delete(int from, int to) {
        if (to > count) to = count;
        if (from < 0 || from > to) throw new StringIndexOutOfBoundsException(from + ".." + to);
        System.arraycopy(value, to, value, from, count - to);
        count -= to - from;
        return this;
    }
    public StringBuilder replace(int from, int to, String s) { delete(from, to); return insert(from, s); }
    public StringBuilder append(char[] c, int off, int n) { for (int i = 0; i < n; i++) append(c[off + i]); return this; }
    public StringBuilder append(CharSequence s, int from, int to) { for (int i = from; i < to; i++) append(s.charAt(i)); return this; }
    public StringBuilder appendCodePoint(int c) {
        if (c < 0x10000) return append((char) c);
        append((char) (0xd800 | ((c - 0x10000) >> 10)));
        return append((char) (0xdc00 | (c & 1023)));
    }
    public int indexOf(String s) { return toString().indexOf(s); }
    public int lastIndexOf(String s) { return toString().lastIndexOf(s); }
    public boolean isEmpty() { return count == 0; }
    public String substring(int from) { return toString().substring(from); }
    public String substring(int from, int to) { return toString().substring(from, to); }
    public CharSequence subSequence(int from, int to) { return substring(from, to); }
    public int compareTo(StringBuilder o) { return toString().compareTo(o.toString()); }
    public String toString() { return new String(value, 0, count); }
    public StringBuilder(CharSequence s) { append(s.toString()); }
}
