package java.time;
import java.time.temporal.*;
public final class Period implements TemporalAmount {
    private final int years, months, days;
    public static final Period ZERO = new Period(0, 0, 0);
    private Period(int y, int m, int d) { years = y; months = m; days = d; }
    public static Period of(int y, int m, int d) { return new Period(y, m, d); }
    public static Period ofDays(int d) { return new Period(0, 0, d); }
    public static Period ofWeeks(int w) { return new Period(0, 0, w * 7); }
    public static Period ofMonths(int m) { return new Period(0, m, 0); }
    public static Period ofYears(int y) { return new Period(y, 0, 0); }
    public static Period between(LocalDate a, LocalDate b) { return a.until(b); }
    public int getYears() { return years; }
    public int getMonths() { return months; }
    public int getDays() { return days; }
    public long toTotalMonths() { return years * 12L + months; }
    public boolean isZero() { return years == 0 && months == 0 && days == 0; }
    public boolean isNegative() { return years < 0 || months < 0 || days < 0; }
    public Period plusDays(long d) { return new Period(years, months, (int) (days + d)); }
    public Period plusMonths(long m) { return new Period(years, (int) (months + m), days); }
    public Period plusYears(long y) { return new Period((int) (years + y), months, days); }
    public Period normalized() { long t = toTotalMonths(); return new Period((int) (t / 12), (int) (t % 12), days); }
    public boolean equals(Object o) { return o instanceof Period && ((Period) o).years == years && ((Period) o).months == months && ((Period) o).days == days; }
    public int hashCode() { return years + (months << 8 | months >>> 24) + (days << 16 | days >>> 16); }
    public String toString() {
        if (isZero()) return "P0D";
        return "P" + (years != 0 ? years + "Y" : "") + (months != 0 ? months + "M" : "") + (days != 0 ? days + "D" : "");
    }
}
