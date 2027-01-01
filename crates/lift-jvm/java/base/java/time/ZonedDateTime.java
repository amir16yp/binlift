package java.time;
import java.time.temporal.*;
import java.time.chrono.*;
import java.time.format.DateTimeFormatter;
public final class ZonedDateTime implements ChronoZonedDateTime<LocalDate> {
    private final LocalDateTime local;
    private final ZoneOffset offset;
    private final ZoneId zone;
    private ZonedDateTime(LocalDateTime l, ZoneOffset o, ZoneId z) { local = l; offset = o; zone = z; }
    public static ZonedDateTime of(LocalDateTime l, ZoneId z) {
        /* A time that a change of clocks skips moves on; one it repeats is the earlier. */
        long as = l.toEpochSecond(ZoneOffset.UTC);
        int before = z.offsetAt(as - 86400).getTotalSeconds(), after = z.offsetAt(as + 86400).getTotalSeconds();
        long early = as - before, late = as - after;
        long moment = z.offsetAt(early).getTotalSeconds() == before ? early : z.offsetAt(late).getTotalSeconds() == after ? late : early;
        return ofInstant(Instant.ofEpochSecond(moment, l.getNano()), z);
    }
    public static ZonedDateTime of(LocalDate d, LocalTime t, ZoneId z) { return of(LocalDateTime.of(d, t), z); }
    public static ZonedDateTime of(int y, int mo, int d, int h, int mi, int s, int n, ZoneId z) { return of(LocalDateTime.of(y, mo, d, h, mi, s).withNano(n), z); }
    public static ZonedDateTime ofInstant(Instant i, ZoneId z) {
        ZoneOffset o = z.offsetAt(i.getEpochSecond());
        return new ZonedDateTime(LocalDateTime.ofEpochSecond(i.getEpochSecond(), i.getNano(), o), o, z);
    }
    public static ZonedDateTime now() { return ofInstant(Instant.now(), ZoneId.systemDefault()); }
    public static ZonedDateTime now(ZoneId z) { return ofInstant(Instant.now(), z); }
    public static ZonedDateTime parse(CharSequence s) { return DateTimeFormatter.ISO_ZONED_DATE_TIME.zoned(s); }
    public Instant toInstant() { return local.toInstant(offset); }
    public long toEpochSecond() { return local.toEpochSecond(offset); }
    public LocalDateTime toLocalDateTime() { return local; }
    public LocalDate toLocalDate() { return local.toLocalDate(); }
    public LocalTime toLocalTime() { return local.toLocalTime(); }
    public ZoneId getZone() { return zone; }
    public ZoneOffset getOffset() { return offset; }
    public int getYear() { return local.getYear(); }
    public int getMonthValue() { return local.getMonthValue(); }
    public Month getMonth() { return local.getMonth(); }
    public int getDayOfMonth() { return local.getDayOfMonth(); }
    public int getDayOfYear() { return local.getDayOfYear(); }
    public DayOfWeek getDayOfWeek() { return local.getDayOfWeek(); }
    public int getHour() { return local.getHour(); }
    public int getMinute() { return local.getMinute(); }
    public int getSecond() { return local.getSecond(); }
    public int getNano() { return local.getNano(); }
    public ZonedDateTime withZoneSameInstant(ZoneId z) { return ofInstant(toInstant(), z); }
    public ZonedDateTime withZoneSameLocal(ZoneId z) { return of(local, z); }
    public ZonedDateTime plusYears(long n) { return of(local.plusYears(n), zone); }
    public ZonedDateTime plusMonths(long n) { return of(local.plusMonths(n), zone); }
    public ZonedDateTime plusWeeks(long n) { return of(local.plusWeeks(n), zone); }
    public ZonedDateTime plusDays(long n) { return of(local.plusDays(n), zone); }
    public ZonedDateTime minusDays(long n) { return plusDays(-n); }
    public ZonedDateTime plusHours(long n) { return ofInstant(toInstant().plusSeconds(n * 3600), zone); }
    public ZonedDateTime plusMinutes(long n) { return ofInstant(toInstant().plusSeconds(n * 60), zone); }
    public ZonedDateTime plusSeconds(long n) { return ofInstant(toInstant().plusSeconds(n), zone); }
    public ZonedDateTime plus(long n, TemporalUnit unit) {
        ChronoUnit u = (ChronoUnit) unit;
        return u.isDateBased() ? of(local.plus(n, u), zone) : ofInstant(toInstant().plus(n, u), zone);
    }
    public long until(Temporal end, TemporalUnit unit) {
        ZonedDateTime e = ((ZonedDateTime) end).withZoneSameInstant(zone);
        return ((ChronoUnit) unit).isDateBased() ? local.until(e.local, unit) : toInstant().until(e.toInstant(), unit);
    }
    public int compareTo(ChronoZonedDateTime<?> other) { ZonedDateTime o = (ZonedDateTime) other; int c = toInstant().compareTo(o.toInstant()); return c != 0 ? c : local.compareTo(o.local); }
    public boolean isBefore(ChronoZonedDateTime<?> other) { ZonedDateTime o = (ZonedDateTime) other; return toInstant().isBefore(o.toInstant()); }
    public boolean isAfter(ChronoZonedDateTime<?> other) { ZonedDateTime o = (ZonedDateTime) other; return toInstant().isAfter(o.toInstant()); }
    public boolean equals(Object o) {
        if (!(o instanceof ZonedDateTime)) return false;
        ZonedDateTime z = (ZonedDateTime) o;
        return local.equals(z.local) && offset.equals(z.offset) && zone.equals(z.zone);
    }
    public int hashCode() { return local.hashCode() ^ offset.hashCode() ^ zone.hashCode(); }
    public String format(DateTimeFormatter f) { return f.format(this); }
    public String toString() { return local.toString() + offset + (zone instanceof ZoneOffset ? "" : "[" + zone + "]"); }
}
