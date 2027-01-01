package java.util;
/** The conversions d, s, c, b, x, X, o, f, e and n, with flags, width and precision. */
public final class Formatter {
    private final StringBuilder out = new StringBuilder();
    public String toString() { return out.toString(); }
    public Formatter format(String f, Object... args) {
        int next = 0;
        for (int i = 0; i < f.length(); i++) {
            char c = f.charAt(i);
            if (c != '%') { out.append(c); continue; }
            boolean left = false, zero = false, plus = false, group = false;
            int width = 0, precision = -1, chosen = -1;
            c = f.charAt(++i);
            while (c == '-' || c == '0' || c == '+' || c == ',') {
                if (c == '-') left = true; else if (c == '0') zero = true; else if (c == '+') plus = true; else group = true;
                c = f.charAt(++i);
            }
            while (c >= '0' && c <= '9') { width = width * 10 + c - '0'; c = f.charAt(++i); }
            if (c == '$') { chosen = width - 1; width = 0; c = f.charAt(++i); }
            if (c == '.') {
                precision = 0;
                for (c = f.charAt(++i); c >= '0' && c <= '9'; c = f.charAt(++i)) precision = precision * 10 + c - '0';
            }
            if (c == '%') { out.append('%'); continue; }
            if (c == 'n') { out.append('\n'); continue; }
            Object a = args[chosen >= 0 ? chosen : next++];
            String s;
            if (c == 'f' || c == 'e') {
                double v = ((Number) a).doubleValue();
                s = v != v || Double.isInfinite(v) ? Double.toString(v) : c == 'f' ? fixed(v, precision < 0 ? 6 : precision) : exponent(v, precision < 0 ? 6 : precision);
            } else if (c == 'x' || c == 'X') {
                s = a instanceof Long ? Long.toHexString((Long) a) : Integer.toHexString(((Number) a).intValue());
                if (c == 'X') s = s.toUpperCase();
            } else if (c == 'o') s = Long.toString(((Number) a).longValue() & (a instanceof Long ? -1L : 0xffffffffL), 8);
            else if (c == 'b') s = String.valueOf(a instanceof Boolean ? (Boolean) a : a != null);
            else if (c == 'c') s = a instanceof Character ? a.toString() : String.valueOf((char) ((Number) a).intValue());
            else if (c == 'd' || c == 's' || c == 'S') {
                s = String.valueOf(a);
                if (c == 'S') s = s.toUpperCase();
                if (c == 's' && precision >= 0 && precision < s.length()) s = s.substring(0, precision);
            } else throw new IllegalArgumentException("unknown conversion " + c);
            if (group) s = grouped(s);
            if (plus && !s.startsWith("-")) s = "+" + s;
            int pad = width - s.length();
            if (pad > 0 && zero && !left) {
                int sign = s.startsWith("-") || s.startsWith("+") ? 1 : 0;
                s = s.substring(0, sign) + "0".repeat(pad) + s.substring(sign);
            } else if (pad > 0) s = left ? s + " ".repeat(pad) : " ".repeat(pad) + s;
            out.append(s);
        }
        return this;
    }
    private static String grouped(String s) {
        int from = s.startsWith("-") ? 1 : 0, to = s.indexOf('.');
        if (to < 0) to = s.length();
        StringBuilder b = new StringBuilder(s);
        for (int i = to - 3; i > from; i -= 3) b.insert(i, ",");
        return b.toString();
    }
    private static String fixed(double v, int precision) {
        String sign = v < 0 || v == 0 && 1 / v < 0 ? "-" : "";
        long scale = 1;
        for (int i = 0; i < precision; i++) scale *= 10;
        long n = Math.round(Math.abs(v) * scale);
        if (precision == 0) return sign + n;
        String frac = Long.toString(n % scale);
        while (frac.length() < precision) frac = "0" + frac;
        return sign + (n / scale) + "." + frac;
    }
    private static String exponent(double v, int precision) {
        int e = 0;
        double a = Math.abs(v);
        while (a >= 10) { a /= 10; e++; }
        while (a != 0 && a < 1) { a *= 10; e--; }
        return (v < 0 ? "-" : "") + fixed(a, precision) + "e" + (e < 0 ? "-" : "+") + (Math.abs(e) < 10 ? "0" : "") + Math.abs(e);
    }
}
