package java.time;
import java.time.temporal.*;
public final class Duration implements Comparable<Duration>, TemporalAmount {
    private final long seconds;
    private final int nanos;
    public static final Duration ZERO = new Duration(0, 0);
    private Duration(long s, int n) { seconds = s; nanos = n; }
    public static Duration ofSeconds(long s, long n) { return new Duration(s + Math.floorDiv(n, 1000000000L), (int) Math.floorMod(n, 1000000000L)); }
    public static Duration ofSeconds(long s) { return new Duration(s, 0); }
    public static Duration ofDays(long d) { return ofSeconds(d * 86400); }
    public static Duration ofHours(long h) { return ofSeconds(h * 3600); }
    public static Duration ofMinutes(long m) { return ofSeconds(m * 60); }
    public static Duration ofMillis(long m) { return ofSeconds(Math.floorDiv(m, 1000L), Math.floorMod(m, 1000L) * 1000000); }
    public static Duration ofNanos(long n) { return ofSeconds(0, n); }
    public static Duration of(long amount, TemporalUnit unit) { return ZERO.plus(amount, unit); }
    public static Duration between(Temporal a, Temporal b) {
        long s = a.until(b, ChronoUnit.SECONDS);
        int n = nanoOf(b) - nanoOf(a);
        /* `until` counts whole seconds towards zero. */
        return ofSeconds(s, n);
    }
    private static int nanoOf(Temporal t) {
        if (t instanceof Instant) return ((Instant) t).getNano();
        if (t instanceof LocalTime) return ((LocalTime) t).getNano();
        if (t instanceof LocalDateTime) return ((LocalDateTime) t).getNano();
        if (t instanceof ZonedDateTime) return ((ZonedDateTime) t).getNano();
        return 0;
    }
    public Duration plus(long amount, TemporalUnit unit) {
        Duration u = unit.getDuration();
        return ofSeconds(seconds + u.seconds * amount, nanos + u.nanos * amount);
    }
    public Duration plus(Duration d) { return ofSeconds(seconds + d.seconds, (long) nanos + d.nanos); }
    public Duration minus(Duration d) { return ofSeconds(seconds - d.seconds, (long) nanos - d.nanos); }
    public Duration plusDays(long d) { return plus(ofDays(d)); }
    public Duration plusHours(long h) { return plus(ofHours(h)); }
    public Duration plusMinutes(long m) { return plus(ofMinutes(m)); }
    public Duration plusSeconds(long s) { return plus(ofSeconds(s)); }
    public Duration plusMillis(long m) { return plus(ofMillis(m)); }
    public Duration plusNanos(long n) { return plus(ofNanos(n)); }
    public Duration minusSeconds(long s) { return minus(ofSeconds(s)); }
    public Duration minusMillis(long m) { return minus(ofMillis(m)); }
    public Duration multipliedBy(long k) { return ofSeconds(seconds * k, nanos * k); }
    public Duration dividedBy(long k) {
        long whole = seconds / k;
        return ofSeconds(whole, ((seconds - whole * k) * 1000000000L + nanos) / k);
    }
    public Duration negated() { return multipliedBy(-1); }
    public Duration abs() { return isNegative() ? negated() : this; }
    public boolean isNegative() { return seconds < 0; }
    public boolean isZero() { return seconds == 0 && nanos == 0; }
    public long getSeconds() { return seconds; }
    public int getNano() { return nanos; }
    public long toDays() { return seconds / 86400; }
    public long toHours() { return seconds / 3600; }
    public long toMinutes() { return seconds / 60; }
    public long toSeconds() { return seconds; }
    public long toMillis() { return seconds * 1000 + nanos / 1000000; }
    public long toNanos() { return seconds * 1000000000L + nanos; }
    public long toDaysPart() { return seconds / 86400; }
    public int toHoursPart() { return (int) (toHours() % 24); }
    public int toMinutesPart() { return (int) (toMinutes() % 60); }
    public int toSecondsPart() { return (int) (seconds % 60); }
    public int toMillisPart() { return nanos / 1000000; }
    public int compareTo(Duration d) { int c = Long.compare(seconds, d.seconds); return c != 0 ? c : nanos - d.nanos; }
    public boolean equals(Object o) { return o instanceof Duration && ((Duration) o).seconds == seconds && ((Duration) o).nanos == nanos; }
    public int hashCode() { return (int) (seconds ^ (seconds >>> 32)) + 51 * nanos; }
    public String toString() {
        if (isZero()) return "PT0S";
        long total = seconds < 0 && nanos > 0 ? seconds + 1 : seconds;
        long hours = total / 3600;
        int minutes = (int) (total % 3600 / 60), secs = (int) (total % 60);
        StringBuilder b = new StringBuilder("PT");
        if (hours != 0) b.append(hours).append('H');
        if (minutes != 0) b.append(minutes).append('M');
        if (secs == 0 && nanos == 0 && b.length() > 2) return b.toString();
        int part = seconds < 0 && nanos > 0 ? 1000000000 - nanos : nanos;
        if (seconds < 0 && nanos > 0 && secs == 0) b.append("-0");
        else b.append(secs);
        if (part > 0) {
            String digits = Long.toString(1000000000L + part).substring(1);
            int end = digits.length();
            while (digits.charAt(end - 1) == '0') end--;
            b.append('.').append(digits.substring(0, end));
        }
        return b.append('S').toString();
    }
}
