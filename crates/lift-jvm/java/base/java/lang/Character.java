package java.lang;
public final class Character implements java.io.Serializable, Comparable<Character> {
    private final char value;
    public Character(char v) { value = v; }
    public static Character valueOf(char v) { return new Character(v); }
    public char charValue() { return value; }
    public int compareTo(Character o) { return value - o.value; }
    public boolean equals(Object o) { return o instanceof Character && ((Character) o).value == value; }
    public int hashCode() { return value; }
    public String toString() { return String.valueOf(value); }
    public static boolean isDigit(char c) { return c >= '0' && c <= '9'; }
    public static boolean isLetter(char c) { return c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z'; }
    public static boolean isLetterOrDigit(char c) { return isLetter(c) || isDigit(c); }
    public static boolean isWhitespace(char c) { return c == ' ' || c >= 9 && c <= 13; }
    public static boolean isUpperCase(char c) { return c >= 'A' && c <= 'Z'; }
    public static boolean isLowerCase(char c) { return c >= 'a' && c <= 'z'; }
    public static int digit(char c, int radix) {
        int d = isDigit(c) ? c - '0' : isLetter(c) ? (c | 32) - 'a' + 10 : -1;
        return d < radix ? d : -1;
    }
    public static char forDigit(int d, int radix) { return d < 0 || d >= radix ? 0 : (char) (d < 10 ? '0' + d : 'a' + d - 10); }
    public static int getNumericValue(char c) { return digit(c, 36); }
    public static boolean isAlphabetic(int c) { return isLetter((char) c); }
    public static String toString(char c) { return String.valueOf(c); }
    public static int compare(char a, char b) { return a - b; }
    public static int toUpperCase(int c) { return c < 0x10000 ? toUpperCase((char) c) : c; }
    public static int toLowerCase(int c) { return c < 0x10000 ? toLowerCase((char) c) : c; }
    public static boolean isDigit(int c) { return c >= '0' && c <= '9'; }
    public static boolean isLetter(int c) { return c < 0x10000 && isLetter((char) c); }
    public static boolean isWhitespace(int c) { return c < 0x10000 && isWhitespace((char) c); }
    public static char toUpperCase(char c) { return isLowerCase(c) ? (char) (c - 32) : c; }
    public static char toLowerCase(char c) { return isUpperCase(c) ? (char) (c + 32) : c; }
    public static int hashCode(char v) { return v; }
    @SuppressWarnings("unchecked") public static final Class<Character> TYPE = (Class<Character>) Class.CHAR;
}
