package java.time;
import java.util.Locale;
import java.time.format.TextStyle;
public enum DayOfWeek {
    MONDAY, TUESDAY, WEDNESDAY, THURSDAY, FRIDAY, SATURDAY, SUNDAY;
    public int getValue() { return ordinal() + 1; }
    public static DayOfWeek of(int v) {
        if (v < 1 || v > values().length) throw new DateTimeException("Invalid value for DayOfWeek: " + v);
        return values()[v - 1];
    }
    public DayOfWeek plus(long n) { return values()[(int) Math.floorMod(ordinal() + n % values().length, (long) values().length)]; }
    public DayOfWeek minus(long n) { return plus(-(n % values().length)); }
    public String getDisplayName(TextStyle style, Locale locale) {
        String full = name().charAt(0) + name().substring(1).toLowerCase();
        return style == TextStyle.FULL || style == TextStyle.FULL_STANDALONE ? full
            : style == TextStyle.NARROW || style == TextStyle.NARROW_STANDALONE ? full.substring(0, 1) : full.substring(0, 3);
    }
}
