package java.time;
import java.time.temporal.*;
import java.time.chrono.*;
import java.time.format.DateTimeFormatter;
public final class LocalDate implements ChronoLocalDate {
    private final int year, month, day;
    public static final LocalDate EPOCH = new LocalDate(1970, 1, 1), MIN = new LocalDate(-999999999, 1, 1), MAX = new LocalDate(999999999, 12, 31);
    private LocalDate(int y, int m, int d) { year = y; month = m; day = d; }
    public static LocalDate of(int y, int m, int d) {
        if (m < 1 || m > 12) throw new DateTimeException("Invalid value for MonthOfYear (valid values 1 - 12): " + m);
        if (d < 1 || d > 31) throw new DateTimeException("Invalid value for DayOfMonth (valid values 1 - 28/31): " + d);
        if (d > Month.of(m).length(leap(y))) {
            if (d == 29) throw new DateTimeException("Invalid date 'February 29' as '" + y + "' is not a leap year");
            throw new DateTimeException("Invalid date '" + Month.of(m).name() + " " + d + "'");
        }
        return new LocalDate(y, m, d);
    }
    public static LocalDate of(int y, Month m, int d) { return of(y, m.getValue(), d); }
    public static LocalDate ofYearDay(int y, int day) { return of(y, 1, 1).plusDays(day - 1); }
    public static LocalDate now() { return LocalDateTime.now().toLocalDate(); }
    public static LocalDate now(ZoneId zone) { return LocalDateTime.now(zone).toLocalDate(); }
    static boolean leap(long y) { return (y & 3) == 0 && (y % 100 != 0 || y % 400 == 0); }
    public static LocalDate ofEpochDay(long epoch) {
        long z = epoch + 719468, era = Math.floorDiv(z, 146097L), doe = z - era * 146097;
        long yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365, y = yoe + era * 400;
        long doy = doe - (365 * yoe + yoe / 4 - yoe / 100), mp = (5 * doy + 2) / 153;
        int d = (int) (doy - (153 * mp + 2) / 5 + 1), m = (int) (mp < 10 ? mp + 3 : mp - 9);
        return new LocalDate((int) (m <= 2 ? y + 1 : y), m, d);
    }
    public long toEpochDay() {
        long y = month <= 2 ? year - 1L : year, era = Math.floorDiv(y, 400L), yoe = y - era * 400;
        long doy = (153 * (month > 2 ? month - 3 : month + 9) + 2) / 5 + day - 1;
        return era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468;
    }
    public static LocalDate parse(CharSequence s) { return parse(s, DateTimeFormatter.ISO_LOCAL_DATE); }
    public static LocalDate parse(CharSequence s, DateTimeFormatter f) { return f.date(s); }
    public int getYear() { return year; }
    public int getMonthValue() { return month; }
    public Month getMonth() { return Month.of(month); }
    public int getDayOfMonth() { return day; }
    public int getDayOfYear() { return (int) (toEpochDay() - new LocalDate(year, 1, 1).toEpochDay()) + 1; }
    public DayOfWeek getDayOfWeek() { return DayOfWeek.of((int) Math.floorMod(toEpochDay() + 3, 7L) + 1); }
    public boolean isLeapYear() { return leap(year); }
    public int lengthOfMonth() { return Month.of(month).length(leap(year)); }
    public int lengthOfYear() { return leap(year) ? 366 : 365; }
    public LocalDate plusDays(long n) { return n == 0 ? this : ofEpochDay(toEpochDay() + n); }
    public LocalDate plusWeeks(long n) { return plusDays(n * 7); }
    public LocalDate plusMonths(long n) {
        if (n == 0) return this;
        long total = year * 12L + month - 1 + n;
        int y = (int) Math.floorDiv(total, 12L), m = (int) Math.floorMod(total, 12L) + 1;
        return new LocalDate(y, m, Math.min(day, Month.of(m).length(leap(y))));
    }
    public LocalDate plusYears(long n) { return plusMonths(n * 12); }
    public LocalDate minusDays(long n) { return plusDays(-n); }
    public LocalDate minusWeeks(long n) { return plusWeeks(-n); }
    public LocalDate minusMonths(long n) { return plusMonths(-n); }
    public LocalDate minusYears(long n) { return plusYears(-n); }
    public LocalDate withDayOfMonth(int d) { return of(year, month, d); }
    public LocalDate withMonth(int m) { return new LocalDate(year, m, Math.min(day, Month.of(m).length(leap(year)))); }
    public LocalDate withYear(int y) { return new LocalDate(y, month, Math.min(day, Month.of(month).length(leap(y)))); }
    public LocalDate plus(long n, TemporalUnit unit) {
        ChronoUnit u = (ChronoUnit) unit;
        switch (u) {
            case DAYS: return plusDays(n);
            case WEEKS: return plusWeeks(n);
            case MONTHS: return plusMonths(n);
            case YEARS: return plusYears(n);
            case DECADES: return plusYears(n * 10);
            case CENTURIES: return plusYears(n * 100);
            case MILLENNIA: return plusYears(n * 1000);
            default: throw new DateTimeException("Unsupported unit: " + u);
        }
    }
    public LocalDate plus(TemporalAmount a) { Period p = (Period) a; return plusMonths(p.toTotalMonths()).plusDays(p.getDays()); }
    public LocalDate minus(TemporalAmount a) { Period p = (Period) a; return plusMonths(-p.toTotalMonths()).plusDays(-p.getDays()); }
    public LocalDate minus(long n, TemporalUnit unit) { return plus(-n, unit); }
    private long months(LocalDate end) {
        long a = (year * 12L + month - 1) * 32 + day, b = (end.year * 12L + end.month - 1) * 32 + end.day;
        return (b - a) / 32;
    }
    public long until(Temporal end, TemporalUnit unit) {
        LocalDate e = (LocalDate) end;
        switch ((ChronoUnit) unit) {
            case DAYS: return e.toEpochDay() - toEpochDay();
            case WEEKS: return (e.toEpochDay() - toEpochDay()) / 7;
            case MONTHS: return months(e);
            case YEARS: return months(e) / 12;
            case DECADES: return months(e) / 120;
            case CENTURIES: return months(e) / 1200;
            case MILLENNIA: return months(e) / 12000;
            default: throw new DateTimeException("Unsupported unit: " + unit);
        }
    }
    public Period until(ChronoLocalDate other) {
        LocalDate end = (LocalDate) other;
        long total = (end.year * 12L + end.month - 1) - (year * 12L + month - 1);
        int days = end.day - day;
        if (total > 0 && days < 0) {
            total--;
            days = (int) (end.toEpochDay() - plusMonths(total).toEpochDay());
        } else if (total < 0 && days > 0) {
            total++;
            days -= end.lengthOfMonth();
        }
        return Period.of((int) (total / 12), (int) (total % 12), days);
    }
    public LocalDateTime atTime(int h, int m) { return LocalDateTime.of(this, LocalTime.of(h, m)); }
    public LocalDateTime atTime(int h, int m, int s) { return LocalDateTime.of(this, LocalTime.of(h, m, s)); }
    public LocalDateTime atTime(LocalTime t) { return LocalDateTime.of(this, t); }
    public LocalDateTime atStartOfDay() { return LocalDateTime.of(this, LocalTime.MIDNIGHT); }
    public ZonedDateTime atStartOfDay(ZoneId zone) { return atStartOfDay().atZone(zone); }
    public int compareTo(ChronoLocalDate other) { LocalDate o = (LocalDate) other; return year != o.year ? year - o.year : month != o.month ? month - o.month : day - o.day; }
    public boolean isBefore(ChronoLocalDate other) { LocalDate o = (LocalDate) other; return compareTo(o) < 0; }
    public boolean isAfter(ChronoLocalDate other) { LocalDate o = (LocalDate) other; return compareTo(o) > 0; }
    public boolean isEqual(ChronoLocalDate other) { LocalDate o = (LocalDate) other; return compareTo(o) == 0; }
    public boolean equals(Object o) { return o instanceof LocalDate && compareTo((LocalDate) o) == 0; }
    public int hashCode() { return (year & 0xFFFFF800) ^ ((year << 11) + (month << 6) + day); }
    public String format(DateTimeFormatter f) { return f.format(this); }
    public String toString() {
        int a = Math.abs(year);
        String y = a < 1000 ? (year < 0 ? "-" : "") + Integer.toString(10000 + a).substring(1) : (year > 9999 ? "+" : "") + year;
        return y + (month < 10 ? "-0" : "-") + month + (day < 10 ? "-0" : "-") + day;
    }
}
