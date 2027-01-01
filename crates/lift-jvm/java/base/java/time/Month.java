package java.time;
import java.util.Locale;
import java.time.format.TextStyle;
public enum Month {
    JANUARY, FEBRUARY, MARCH, APRIL, MAY, JUNE, JULY, AUGUST, SEPTEMBER, OCTOBER, NOVEMBER, DECEMBER;
    public int getValue() { return ordinal() + 1; }
    public static Month of(int v) {
        if (v < 1 || v > values().length) throw new DateTimeException("Invalid value for Month: " + v);
        return values()[v - 1];
    }
    public Month plus(long n) { return values()[(int) Math.floorMod(ordinal() + n % values().length, (long) values().length)]; }
    public Month minus(long n) { return plus(-(n % values().length)); }
    public String getDisplayName(TextStyle style, Locale locale) {
        String full = name().charAt(0) + name().substring(1).toLowerCase();
        return style == TextStyle.FULL || style == TextStyle.FULL_STANDALONE ? full
            : style == TextStyle.NARROW || style == TextStyle.NARROW_STANDALONE ? full.substring(0, 1) : full.substring(0, 3);
    }
    public int length(boolean leap) { return this == FEBRUARY ? (leap ? 29 : 28) : this == APRIL || this == JUNE || this == SEPTEMBER || this == NOVEMBER ? 30 : 31; }
    public int maxLength() { return length(true); }
    public int minLength() { return length(false); }
}
