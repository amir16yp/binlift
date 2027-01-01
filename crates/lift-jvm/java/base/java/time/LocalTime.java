package java.time;
import java.time.temporal.*;
import java.time.format.DateTimeFormatter;
public final class LocalTime implements Temporal, Comparable<LocalTime> {
    private final int hour, minute, second, nano;
    public static final LocalTime MIDNIGHT = new LocalTime(0, 0, 0, 0), MIN = MIDNIGHT, NOON = new LocalTime(12, 0, 0, 0), MAX = new LocalTime(23, 59, 59, 999999999);
    private LocalTime(int h, int m, int s, int n) { hour = h; minute = m; second = s; nano = n; }
    public static LocalTime of(int h, int m) { return of(h, m, 0, 0); }
    public static LocalTime of(int h, int m, int s) { return of(h, m, s, 0); }
    public static LocalTime of(int h, int m, int s, int n) {
        if (h < 0 || h > 23) throw new DateTimeException("Invalid value for HourOfDay (valid values 0 - 23): " + h);
        if (m < 0 || m > 59) throw new DateTimeException("Invalid value for MinuteOfHour (valid values 0 - 59): " + m);
        if (s < 0 || s > 59) throw new DateTimeException("Invalid value for SecondOfMinute (valid values 0 - 59): " + s);
        return new LocalTime(h, m, s, n);
    }
    public static LocalTime ofNanoOfDay(long n) { return new LocalTime((int) (n / 3600000000000L), (int) (n / 60000000000L % 60), (int) (n / 1000000000L % 60), (int) (n % 1000000000L)); }
    public static LocalTime ofSecondOfDay(long s) { return ofNanoOfDay(s * 1000000000L); }
    public static LocalTime now() { return LocalDateTime.now().toLocalTime(); }
    public static LocalTime parse(CharSequence s) { return parse(s, DateTimeFormatter.ISO_LOCAL_TIME); }
    public static LocalTime parse(CharSequence s, DateTimeFormatter f) { return f.time(s); }
    public int getHour() { return hour; }
    public int getMinute() { return minute; }
    public int getSecond() { return second; }
    public int getNano() { return nano; }
    public long toNanoOfDay() { return (hour * 3600L + minute * 60 + second) * 1000000000L + nano; }
    public int toSecondOfDay() { return hour * 3600 + minute * 60 + second; }
    private LocalTime add(long n, long unit) {
        long day = 86400000000000L;
        return ofNanoOfDay(Math.floorMod(toNanoOfDay() + Math.floorMod(n, day / unit) * unit, day));
    }
    public LocalTime plusHours(long n) { return add(n, 3600000000000L); }
    public LocalTime plusMinutes(long n) { return add(n, 60000000000L); }
    public LocalTime plusSeconds(long n) { return add(n, 1000000000L); }
    public LocalTime plusNanos(long n) { return add(n, 1); }
    public LocalTime minusHours(long n) { return plusHours(-n); }
    public LocalTime minusMinutes(long n) { return plusMinutes(-n); }
    public LocalTime minusSeconds(long n) { return plusSeconds(-n); }
    public LocalTime withHour(int h) { return of(h, minute, second, nano); }
    public LocalTime withMinute(int m) { return of(hour, m, second, nano); }
    public LocalTime withSecond(int s) { return of(hour, minute, s, nano); }
    public LocalTime withNano(int n) { return of(hour, minute, second, n); }
    public LocalTime plus(long n, TemporalUnit unit) {
        ChronoUnit u = (ChronoUnit) unit;
        if (u == ChronoUnit.DAYS) return this;
        if (u.isDateBased()) throw new DateTimeException("Unsupported unit: " + u);
        return add(n, u.nanos());
    }
    public LocalTime plus(Duration d) { return plusNanos(d.toNanos() % 86400000000000L); }
    public LocalTime minus(Duration d) { return plusNanos(-(d.toNanos() % 86400000000000L)); }
    public LocalTime truncatedTo(TemporalUnit unit) { long u = ((ChronoUnit) unit).nanos(); return ofNanoOfDay(toNanoOfDay() / u * u); }
    public long until(Temporal end, TemporalUnit unit) { return (((LocalTime) end).toNanoOfDay() - toNanoOfDay()) / ((ChronoUnit) unit).nanos(); }
    public int compareTo(LocalTime o) { return Long.compare(toNanoOfDay(), o.toNanoOfDay()); }
    public boolean isBefore(LocalTime o) { return compareTo(o) < 0; }
    public boolean isAfter(LocalTime o) { return compareTo(o) > 0; }
    public boolean equals(Object o) { return o instanceof LocalTime && compareTo((LocalTime) o) == 0; }
    public int hashCode() { long n = toNanoOfDay(); return (int) (n ^ (n >>> 32)); }
    public String format(DateTimeFormatter f) { return f.format(this); }
    public String toString() {
        StringBuilder b = new StringBuilder();
        b.append(hour < 10 ? "0" : "").append(hour).append(minute < 10 ? ":0" : ":").append(minute);
        if (second > 0 || nano > 0) {
            b.append(second < 10 ? ":0" : ":").append(second);
            if (nano > 0) {
                int digits = nano % 1000000 == 0 ? 3 : nano % 1000 == 0 ? 6 : 9;
                b.append('.').append(Long.toString(1000000000L + nano).substring(1, 1 + digits));
            }
        }
        return b.toString();
    }
}
