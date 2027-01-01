package java.time;
import java.time.temporal.*;
import java.time.format.DateTimeFormatter;
public final class Instant implements Temporal, Comparable<Instant> {
    private final long seconds;
    private final int nanos;
    public static final Instant EPOCH = new Instant(0, 0);
    private Instant(long s, int n) { seconds = s; nanos = n; }
    public static Instant ofEpochSecond(long s, long n) { return new Instant(s + Math.floorDiv(n, 1000000000L), (int) Math.floorMod(n, 1000000000L)); }
    public static Instant ofEpochSecond(long s) { return new Instant(s, 0); }
    public static Instant ofEpochMilli(long m) { return new Instant(Math.floorDiv(m, 1000L), (int) Math.floorMod(m, 1000L) * 1000000); }
    public static Instant now() { return ofEpochMilli(System.currentTimeMillis()); }
    public static Instant parse(CharSequence s) { return DateTimeFormatter.ISO_ZONED_DATE_TIME.zoned(s).toInstant(); }
    public long getEpochSecond() { return seconds; }
    public int getNano() { return nanos; }
    public long toEpochMilli() { return seconds * 1000 + nanos / 1000000; }
    public Instant plusSeconds(long s) { return ofEpochSecond(seconds + s, nanos); }
    public Instant plusMillis(long m) { return ofEpochSecond(seconds + m / 1000, nanos + (m % 1000) * 1000000); }
    public Instant plusNanos(long n) { return ofEpochSecond(seconds + n / 1000000000L, nanos + n % 1000000000L); }
    public Instant minusSeconds(long s) { return plusSeconds(-s); }
    public Instant minusMillis(long m) { return plusMillis(-m); }
    public Instant plus(long n, TemporalUnit unit) {
        ChronoUnit u = (ChronoUnit) unit;
        if (u.ordinal() > ChronoUnit.DAYS.ordinal()) throw new DateTimeException("Unsupported unit: " + u);
        Duration d = u.getDuration().multipliedBy(n);
        return ofEpochSecond(seconds + d.getSeconds(), (long) nanos + d.getNano());
    }
    public Instant plus(Duration d) { return ofEpochSecond(seconds + d.getSeconds(), (long) nanos + d.getNano()); }
    public Instant minus(Duration d) { return ofEpochSecond(seconds - d.getSeconds(), (long) nanos - d.getNano()); }
    public Instant truncatedTo(TemporalUnit unit) {
        long u = ((ChronoUnit) unit).nanos(), of = Math.floorMod(seconds, 86400L) * 1000000000L + nanos;
        return ofEpochSecond(seconds - Math.floorMod(seconds, 86400L), of / u * u);
    }
    public long until(Temporal end, TemporalUnit unit) {
        Instant e = (Instant) end;
        long s = e.seconds - seconds;
        int n = e.nanos - nanos;
        ChronoUnit u = (ChronoUnit) unit;
        if (u.nanos() >= 1000000000L) {
            if (s > 0 && n < 0) s--; else if (s < 0 && n > 0) s++;
            return s / (u.nanos() / 1000000000L);
        }
        return (s * 1000000000L + n) / u.nanos();
    }
    public ZonedDateTime atZone(ZoneId z) { return ZonedDateTime.ofInstant(this, z); }
    public int compareTo(Instant o) { int c = Long.compare(seconds, o.seconds); return c != 0 ? c : nanos - o.nanos; }
    public boolean isBefore(Instant o) { return compareTo(o) < 0; }
    public boolean isAfter(Instant o) { return compareTo(o) > 0; }
    public boolean equals(Object o) { return o instanceof Instant && compareTo((Instant) o) == 0; }
    public int hashCode() { return (int) (seconds ^ (seconds >>> 32)) + 51 * nanos; }
    public String toString() {
        LocalDateTime t = LocalDateTime.ofEpochSecond(seconds, nanos, ZoneOffset.UTC);
        String s = t.toString();
        if (t.getSecond() == 0 && t.getNano() == 0) s += ":00";
        return s + "Z";
    }
}
