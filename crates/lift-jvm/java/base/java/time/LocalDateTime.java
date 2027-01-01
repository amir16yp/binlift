package java.time;
import java.time.temporal.*;
import java.time.chrono.*;
import java.time.format.DateTimeFormatter;
public final class LocalDateTime implements ChronoLocalDateTime<LocalDate> {
    private final LocalDate date;
    private final LocalTime time;
    private LocalDateTime(LocalDate d, LocalTime t) { date = d; time = t; }
    public static LocalDateTime of(LocalDate d, LocalTime t) { return new LocalDateTime(d, t); }
    public static LocalDateTime of(int y, int mo, int d, int h, int mi) { return new LocalDateTime(LocalDate.of(y, mo, d), LocalTime.of(h, mi)); }
    public static LocalDateTime of(int y, int mo, int d, int h, int mi, int s) { return new LocalDateTime(LocalDate.of(y, mo, d), LocalTime.of(h, mi, s)); }
    public static LocalDateTime of(int y, Month mo, int d, int h, int mi) { return of(y, mo.getValue(), d, h, mi); }
    public static LocalDateTime now() { return now(ZoneId.systemDefault()); }
    public static LocalDateTime now(ZoneId zone) { return ofInstant(Instant.now(), zone); }
    public static LocalDateTime ofInstant(Instant i, ZoneId zone) { return ofEpochSecond(i.getEpochSecond(), i.getNano(), zone.offsetAt(i.getEpochSecond())); }
    public static LocalDateTime ofEpochSecond(long seconds, int nano, ZoneOffset offset) {
        long local = seconds + offset.getTotalSeconds();
        return new LocalDateTime(LocalDate.ofEpochDay(Math.floorDiv(local, 86400L)), LocalTime.ofNanoOfDay(Math.floorMod(local, 86400L) * 1000000000L + nano));
    }
    public static LocalDateTime parse(CharSequence s) { return parse(s, DateTimeFormatter.ISO_LOCAL_DATE_TIME); }
    public static LocalDateTime parse(CharSequence s, DateTimeFormatter f) { return f.dateTime(s); }
    public LocalDate toLocalDate() { return date; }
    public LocalTime toLocalTime() { return time; }
    public int getYear() { return date.getYear(); }
    public int getMonthValue() { return date.getMonthValue(); }
    public Month getMonth() { return date.getMonth(); }
    public int getDayOfMonth() { return date.getDayOfMonth(); }
    public int getDayOfYear() { return date.getDayOfYear(); }
    public DayOfWeek getDayOfWeek() { return date.getDayOfWeek(); }
    public int getHour() { return time.getHour(); }
    public int getMinute() { return time.getMinute(); }
    public int getSecond() { return time.getSecond(); }
    public int getNano() { return time.getNano(); }
    private LocalDateTime with(LocalDate d, LocalTime t) { return d == date && t == time ? this : new LocalDateTime(d, t); }
    private LocalDateTime add(long n, long unit) {
        long day = 86400000000000L, per = day / unit;
        long days = n / per, rest = (n % per) * unit + time.toNanoOfDay();
        days += Math.floorDiv(rest, day);
        return with(date.plusDays(days), LocalTime.ofNanoOfDay(Math.floorMod(rest, day)));
    }
    public LocalDateTime plusYears(long n) { return with(date.plusYears(n), time); }
    public LocalDateTime plusMonths(long n) { return with(date.plusMonths(n), time); }
    public LocalDateTime plusWeeks(long n) { return with(date.plusWeeks(n), time); }
    public LocalDateTime plusDays(long n) { return with(date.plusDays(n), time); }
    public LocalDateTime plusHours(long n) { return add(n, 3600000000000L); }
    public LocalDateTime plusMinutes(long n) { return add(n, 60000000000L); }
    public LocalDateTime plusSeconds(long n) { return add(n, 1000000000L); }
    public LocalDateTime plusNanos(long n) { return add(n, 1); }
    public LocalDateTime minusYears(long n) { return plusYears(-n); }
    public LocalDateTime minusMonths(long n) { return plusMonths(-n); }
    public LocalDateTime minusWeeks(long n) { return plusWeeks(-n); }
    public LocalDateTime minusDays(long n) { return plusDays(-n); }
    public LocalDateTime minusHours(long n) { return plusHours(-n); }
    public LocalDateTime minusMinutes(long n) { return plusMinutes(-n); }
    public LocalDateTime minusSeconds(long n) { return plusSeconds(-n); }
    public LocalDateTime withYear(int v) { return with(date.withYear(v), time); }
    public LocalDateTime withMonth(int v) { return with(date.withMonth(v), time); }
    public LocalDateTime withDayOfMonth(int v) { return with(date.withDayOfMonth(v), time); }
    public LocalDateTime withHour(int v) { return with(date, time.withHour(v)); }
    public LocalDateTime withMinute(int v) { return with(date, time.withMinute(v)); }
    public LocalDateTime withSecond(int v) { return with(date, time.withSecond(v)); }
    public LocalDateTime withNano(int v) { return with(date, time.withNano(v)); }
    public LocalDateTime plus(long n, TemporalUnit unit) {
        ChronoUnit u = (ChronoUnit) unit;
        return u.isDateBased() ? with(date.plus(n, u), time) : add(n, u.nanos());
    }
    public LocalDateTime minus(long n, TemporalUnit unit) { return plus(-n, unit); }
    public LocalDateTime plus(TemporalAmount a) { return a instanceof Period ? with(date.plus(a), time) : plusSeconds(((Duration) a).getSeconds()).plusNanos(((Duration) a).getNano()); }
    public LocalDateTime minus(TemporalAmount a) { return a instanceof Period ? with(date.minus(a), time) : plusSeconds(-((Duration) a).getSeconds()).plusNanos(-((Duration) a).getNano()); }
    public LocalDateTime truncatedTo(TemporalUnit unit) { return with(date, time.truncatedTo(unit)); }
    public long until(Temporal end, TemporalUnit unit) {
        LocalDateTime e = (LocalDateTime) end;
        ChronoUnit u = (ChronoUnit) unit;
        if (u.isTimeBased()) {
            long days = e.date.toEpochDay() - date.toEpochDay(), rest = e.time.toNanoOfDay() - time.toNanoOfDay();
            long day = 86400000000000L, per = day / u.nanos();
            if (days > 0 && rest < 0) { days--; rest += day; } else if (days < 0 && rest > 0) { days++; rest -= day; }
            return days * per + rest / u.nanos();
        }
        LocalDate d = e.date;
        if (d.isAfter(date) && e.time.isBefore(time)) d = d.minusDays(1);
        else if (d.isBefore(date) && e.time.isAfter(time)) d = d.plusDays(1);
        return date.until(d, u);
    }
    public ZonedDateTime atZone(ZoneId zone) { return ZonedDateTime.of(this, zone); }
    public Instant toInstant(ZoneOffset offset) { return Instant.ofEpochSecond(toEpochSecond(offset), getNano()); }
    public long toEpochSecond(ZoneOffset offset) { return date.toEpochDay() * 86400 + time.toSecondOfDay() - offset.getTotalSeconds(); }
    public int compareTo(ChronoLocalDateTime<?> other) { LocalDateTime o = (LocalDateTime) other; int c = date.compareTo(o.date); return c != 0 ? c : time.compareTo(o.time); }
    public boolean isBefore(ChronoLocalDateTime<?> other) { LocalDateTime o = (LocalDateTime) other; return compareTo(o) < 0; }
    public boolean isAfter(ChronoLocalDateTime<?> other) { LocalDateTime o = (LocalDateTime) other; return compareTo(o) > 0; }
    public boolean isEqual(ChronoLocalDateTime<?> other) { LocalDateTime o = (LocalDateTime) other; return compareTo(o) == 0; }
    public boolean equals(Object o) { return o instanceof LocalDateTime && compareTo((LocalDateTime) o) == 0; }
    public int hashCode() { return date.hashCode() ^ time.hashCode(); }
    public String format(DateTimeFormatter f) { return f.format(this); }
    public String toString() { return date + "T" + time; }
}
