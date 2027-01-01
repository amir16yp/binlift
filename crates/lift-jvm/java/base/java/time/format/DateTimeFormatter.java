package java.time.format;
import java.time.*;
import java.time.temporal.TemporalAccessor;
import java.util.Locale;
/** The patterns' letters y u M L d D E a H h K k m s S n Z z X x V, with quoting and optional parts. */
public final class DateTimeFormatter {
    private final String pattern;
    private final ZoneId zone;
    private DateTimeFormatter(String pattern, ZoneId zone) { this.pattern = pattern; this.zone = zone; }
    /* The ISO forms are those of toString, with what toString leaves out put back. */
    public static final DateTimeFormatter ISO_LOCAL_DATE = new DateTimeFormatter("uuuu-MM-dd", null),
        ISO_DATE = ISO_LOCAL_DATE,
        ISO_LOCAL_TIME = new DateTimeFormatter("HH:mm[:ss[~]]", null),
        ISO_TIME = ISO_LOCAL_TIME,
        ISO_LOCAL_DATE_TIME = new DateTimeFormatter("uuuu-MM-dd'T'HH:mm[:ss[~]]", null),
        ISO_DATE_TIME = ISO_LOCAL_DATE_TIME,
        ISO_ZONED_DATE_TIME = new DateTimeFormatter("uuuu-MM-dd'T'HH:mm[:ss[~]]XXX['['VV']']", null),
        ISO_OFFSET_DATE_TIME = new DateTimeFormatter("uuuu-MM-dd'T'HH:mm[:ss[~]]XXX", null),
        ISO_INSTANT = new DateTimeFormatter("uuuu-MM-dd'T'HH:mm:ss[~]X", ZoneOffset.UTC),
        BASIC_ISO_DATE = new DateTimeFormatter("uuuuMMdd", null);
    public static DateTimeFormatter ofPattern(String p) { return new DateTimeFormatter(p, null); }
    public static DateTimeFormatter ofPattern(String p, Locale locale) { return ofPattern(p); }
    public static DateTimeFormatter ofLocalizedDate(FormatStyle s) { return ofPattern(date(s)); }
    public static DateTimeFormatter ofLocalizedTime(FormatStyle s) { return ofPattern(time(s)); }
    public static DateTimeFormatter ofLocalizedDateTime(FormatStyle s) { return ofPattern(date(s) + (s == FormatStyle.SHORT || s == FormatStyle.MEDIUM ? ", " : " 'at' ") + time(s)); }
    public static DateTimeFormatter ofLocalizedDateTime(FormatStyle d, FormatStyle t) { return ofPattern(date(d) + ", " + time(t)); }
    /* The US forms. */
    private static String date(FormatStyle s) { return s == FormatStyle.SHORT ? "M/d/yy" : s == FormatStyle.MEDIUM ? "MMM d, y" : s == FormatStyle.LONG ? "MMMM d, y" : "EEEE, MMMM d, y"; }
    private static String time(FormatStyle s) { return s == FormatStyle.SHORT ? "h:mm\u202fa" : "h:mm:ss\u202fa"; }
    public DateTimeFormatter withZone(ZoneId z) { return new DateTimeFormatter(pattern, z); }
    public DateTimeFormatter withLocale(Locale l) { return this; }

    private static final class Values {
        LocalDate date;
        LocalTime time;
        ZoneOffset offset;
        ZoneId zone;
    }
    private static int run(String p, int at) {
        int end = at + 1;
        while (end < p.length() && p.charAt(end) == p.charAt(at)) end++;
        return end - at;
    }
    private static String pad(long v, int width) {
        String s = Long.toString(Math.abs(v));
        while (s.length() < width) s = "0" + s;
        return v < 0 ? "-" + s : s;
    }
    private static String text(Enum<?> e, int n) {
        String full = e.name().charAt(0) + e.name().substring(1).toLowerCase();
        return n == 4 ? full : n == 5 ? full.substring(0, 1) : full.substring(0, 3);
    }

    public String format(TemporalAccessor t) {
        Values v = new Values();
        if (t instanceof Instant && zone != null) t = ZonedDateTime.ofInstant((Instant) t, zone);
        if (t instanceof ZonedDateTime) {
            ZonedDateTime z = (ZonedDateTime) t;
            if (zone != null) z = z.withZoneSameInstant(zone);
            v.date = z.toLocalDate(); v.time = z.toLocalTime(); v.offset = z.getOffset(); v.zone = z.getZone();
        } else if (t instanceof LocalDateTime) {
            v.date = ((LocalDateTime) t).toLocalDate(); v.time = ((LocalDateTime) t).toLocalTime(); v.zone = zone;
        } else if (t instanceof LocalDate) v.date = (LocalDate) t;
        else if (t instanceof LocalTime) v.time = (LocalTime) t;
        else throw new DateTimeException("Unable to format " + t);
        StringBuilder out = new StringBuilder();
        format(pattern, v, out);
        return out.toString();
    }
    private static <T> T need(T t, char c) {
        if (t == null) throw new DateTimeException("Unsupported field: " + c);
        return t;
    }
    private void format(String p, Values v, StringBuilder out) {
        int optional = 0;
        for (int i = 0; i < p.length();) {
            char c = p.charAt(i);
            if (c == '\'') {
                int end = p.indexOf('\'', i + 1);
                if (end < 0) throw new IllegalArgumentException("Pattern ends with an incomplete string literal: " + p);
                out.append(end == i + 1 ? "'" : p.substring(i + 1, end));
                i = end + 1;
                continue;
            }
            if (c == '[') {
                /* A part that the value has nothing for is left out. */
                int end = closing(p, i), from = out.length();
                try { format(p.substring(i + 1, end), v, out); }
                catch (DateTimeException e) { out.setLength(from); }
                i = end + 1;
                continue;
            }
            if (c == '~') {
                /* The ISO fraction: as many of three, six or nine digits as it takes. */
                int n = need(v.time, c).getNano();
                if (n > 0) out.append('.').append(pad(n, 9).substring(0, n % 1000000 == 0 ? 3 : n % 1000 == 0 ? 6 : 9));
                i++;
                continue;
            }
            int n = run(p, i);
            i += n;
            switch (c) {
                case 'y': case 'u': {
                    int y = need(v.date, c).getYear();
                    out.append(n == 2 ? pad(Math.floorMod(y, 100), 2) : pad(y, n));
                    break;
                }
                case 'M': case 'L': out.append(n >= 3 ? text(need(v.date, c).getMonth(), n) : pad(need(v.date, c).getMonthValue(), n)); break;
                case 'd': out.append(pad(need(v.date, c).getDayOfMonth(), n)); break;
                case 'D': out.append(pad(need(v.date, c).getDayOfYear(), n)); break;
                case 'E': out.append(text(need(v.date, c).getDayOfWeek(), n < 4 ? 3 : n)); break;
                case 'a': out.append(need(v.time, c).getHour() < 12 ? "AM" : "PM"); break;
                case 'H': out.append(pad(need(v.time, c).getHour(), n)); break;
                case 'h': out.append(pad((need(v.time, c).getHour() + 11) % 12 + 1, n)); break;
                case 'K': out.append(pad(need(v.time, c).getHour() % 12, n)); break;
                case 'k': out.append(pad((need(v.time, c).getHour() + 23) % 24 + 1, n)); break;
                case 'm': out.append(pad(need(v.time, c).getMinute(), n)); break;
                case 's': out.append(pad(need(v.time, c).getSecond(), n)); break;
                case 'S': out.append(pad(need(v.time, c).getNano(), 9).substring(0, n)); break;
                case 'n': out.append(pad(need(v.time, c).getNano(), n)); break;
                case 'V': out.append(need(v.zone, c).getId()); break;
                case 'z': out.append(need(v.zone, c).getId()); break;
                case 'X': case 'x': case 'Z': {
                    int s = need(v.offset, c).getTotalSeconds(), a = Math.abs(s);
                    if (c == 'X' && s == 0) { out.append('Z'); break; }
                    out.append(s < 0 ? '-' : '+').append(pad(a / 3600, 2));
                    if (c != 'Z' && n >= 3) out.append(':');
                    if (c == 'Z' || n >= 2 || a % 3600 != 0) out.append(pad(a / 60 % 60, 2));
                    break;
                }
                default:
                    if (Character.isLetter(c)) throw new IllegalArgumentException("Unknown pattern letter: " + c);
                    for (int k = 0; k < n; k++) out.append(c);
            }
        }
    }
    private static int closing(String p, int at) {
        int depth = 0;
        for (int i = at; i < p.length(); i++) {
            char c = p.charAt(i);
            if (c == '\'') i = p.indexOf('\'', i + 1);
            else if (c == '[') depth++;
            else if (c == ']' && --depth == 0) return i;
        }
        return p.length() - 1;
    }

    /* ---- reading ---- */

    private static final class Reading {
        final String text;
        int at;
        int year = Integer.MIN_VALUE, month = -1, day = -1, dayOfYear = -1, hour = -1, half = -1, pm = -1, minute = 0, second = 0, nano = 0;
        ZoneOffset offset;
        ZoneId zone;
        Reading(String text) { this.text = text; }
        DateTimeParseException fail() { return new DateTimeParseException("Text '" + text + "' could not be parsed at index " + at, text, at); }
        int number(int min, int max) {
            int from = at, v = 0;
            while (at < text.length() && at - from < max && Character.isDigit(text.charAt(at))) v = v * 10 + text.charAt(at++) - '0';
            if (at - from < min) { at = from; throw fail(); }
            return v;
        }
        int name(Enum<?>[] all, int n) {
            for (Enum<?> e : all) {
                String s = DateTimeFormatter.text(e, n < 4 ? 3 : n);
                if (text.regionMatches(true, at, s, 0, s.length())) { at += s.length(); return e.ordinal() + 1; }
            }
            throw fail();
        }
    }
    private void read(String p, Reading r) {
        for (int i = 0; i < p.length();) {
            char c = p.charAt(i);
            if (c == '\'') {
                int end = p.indexOf('\'', i + 1);
                String literal = end == i + 1 ? "'" : p.substring(i + 1, end);
                if (!r.text.startsWith(literal, r.at)) throw r.fail();
                r.at += literal.length();
                i = end + 1;
                continue;
            }
            if (c == '[') {
                int end = closing(p, i), from = r.at;
                try { read(p.substring(i + 1, end), r); }
                catch (DateTimeParseException e) { r.at = from; }
                i = end + 1;
                continue;
            }
            if (c == '~') {
                if (r.at < r.text.length() && r.text.charAt(r.at) == '.') {
                    r.at++;
                    int from = r.at, v = r.number(1, 9);
                    for (int k = r.at - from; k < 9; k++) v *= 10;
                    r.nano = v;
                }
                i++;
                continue;
            }
            int n = run(p, i);
            i += n;
            /* Digits that run on into the next field take only their own width. */
            boolean abut = i < p.length() && "yuMdHhmsS".indexOf(p.charAt(i)) >= 0;
            int max = n > 1 && abut ? n : 2;
            switch (c) {
                case 'y': case 'u': r.year = n == 2 ? 2000 + r.number(2, 2) : r.number(n, abut ? n : 9); break;
                case 'M': case 'L': r.month = n >= 3 ? r.name(Month.values(), n) : r.number(n, max); break;
                case 'd': r.day = r.number(n, max); break;
                case 'D': r.dayOfYear = r.number(n, 3); break;
                case 'E': r.name(DayOfWeek.values(), n); break;
                case 'a':
                    if (r.text.regionMatches(true, r.at, "AM", 0, 2)) r.pm = 0;
                    else if (r.text.regionMatches(true, r.at, "PM", 0, 2)) r.pm = 1;
                    else throw r.fail();
                    r.at += 2;
                    break;
                case 'H': case 'k': r.hour = r.number(n, max) % 24; break;
                case 'h': case 'K': r.half = r.number(n, max) % 12; break;
                case 'm': r.minute = r.number(n, max); break;
                case 's': r.second = r.number(n, max); break;
                case 'S': {
                    int v = r.number(n, n);
                    for (int k = n; k < 9; k++) v *= 10;
                    r.nano = v;
                    break;
                }
                case 'V': case 'z': {
                    int from = r.at;
                    while (r.at < r.text.length() && r.text.charAt(r.at) != ']' && r.text.charAt(r.at) != ' ') r.at++;
                    r.zone = ZoneId.of(r.text.substring(from, r.at));
                    break;
                }
                case 'X': case 'x': case 'Z': {
                    if (r.at >= r.text.length()) throw r.fail();
                    char sign = r.text.charAt(r.at);
                    if (sign == 'Z') { r.at++; r.offset = ZoneOffset.UTC; break; }
                    if (sign != '+' && sign != '-') throw r.fail();
                    r.at++;
                    int h = r.number(2, 2), m = 0;
                    if (r.at < r.text.length() && r.text.charAt(r.at) == ':') r.at++;
                    if (r.at < r.text.length() && Character.isDigit(r.text.charAt(r.at))) m = r.number(2, 2);
                    r.offset = ZoneOffset.ofTotalSeconds((sign == '-' ? -1 : 1) * (h * 3600 + m * 60));
                    break;
                }
                default:
                    for (int k = 0; k < n; k++) {
                        if (r.at >= r.text.length() || r.text.charAt(r.at) != c) throw r.fail();
                        r.at++;
                    }
            }
        }
    }
    private Reading parsed(CharSequence s) {
        Reading r = new Reading(s.toString());
        read(pattern, r);
        if (r.at != r.text.length()) throw new DateTimeParseException("Text '" + r.text + "' could not be parsed, unparsed text found at index " + r.at, s, r.at);
        return r;
    }
    private static LocalDate dateOf(Reading r) {
        try {
            if (r.year != Integer.MIN_VALUE && r.dayOfYear > 0) return LocalDate.ofYearDay(r.year, r.dayOfYear);
            if (r.year != Integer.MIN_VALUE && r.month > 0 && r.day > 0) return LocalDate.of(r.year, r.month, r.day);
        } catch (DateTimeException e) {
            throw new DateTimeParseException("Text '" + r.text + "' could not be parsed: " + e.getMessage(), r.text, 0);
        }
        throw new DateTimeParseException("Text '" + r.text + "' could not be parsed: Unable to obtain LocalDate", r.text, 0);
    }
    private static LocalTime timeOf(Reading r) {
        int h = r.hour >= 0 ? r.hour : r.half >= 0 && r.pm >= 0 ? r.half + 12 * r.pm : -1;
        if (h < 0) throw new DateTimeParseException("Text '" + r.text + "' could not be parsed: Unable to obtain LocalTime", r.text, 0);
        try { return LocalTime.of(h, r.minute, r.second, r.nano); }
        catch (DateTimeException e) { throw new DateTimeParseException("Text '" + r.text + "' could not be parsed: " + e.getMessage(), r.text, 0); }
    }
    public LocalDate date(CharSequence s) { return dateOf(parsed(s)); }
    public LocalTime time(CharSequence s) { return timeOf(parsed(s)); }
    public LocalDateTime dateTime(CharSequence s) { Reading r = parsed(s); return LocalDateTime.of(dateOf(r), timeOf(r)); }
    public ZonedDateTime zoned(CharSequence s) {
        Reading r = parsed(s);
        LocalDateTime t = LocalDateTime.of(dateOf(r), timeOf(r));
        if (r.offset == null) return ZonedDateTime.of(t, r.zone != null ? r.zone : zone != null ? zone : ZoneOffset.UTC);
        Instant i = t.toInstant(r.offset);
        return ZonedDateTime.ofInstant(i, r.zone != null ? r.zone : r.offset);
    }
    public String toString() { return pattern; }
}
