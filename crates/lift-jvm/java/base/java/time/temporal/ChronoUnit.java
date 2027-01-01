package java.time.temporal;
import java.time.Duration;
public enum ChronoUnit implements TemporalUnit {
    NANOS("Nanos", 0, 1), MICROS("Micros", 0, 1000), MILLIS("Millis", 0, 1000000), SECONDS("Seconds", 1, 0), MINUTES("Minutes", 60, 0),
    HOURS("Hours", 3600, 0), HALF_DAYS("HalfDays", 43200, 0), DAYS("Days", 86400, 0), WEEKS("Weeks", 604800, 0), MONTHS("Months", 2629746, 0),
    YEARS("Years", 31556952, 0), DECADES("Decades", 315569520, 0), CENTURIES("Centuries", 3155695200L, 0), MILLENNIA("Millennia", 31556952000L, 0);
    private final String name;
    private final long seconds;
    private final int nanos;
    ChronoUnit(String name, long seconds, int nanos) { this.name = name; this.seconds = seconds; this.nanos = nanos; }
    public Duration getDuration() { return Duration.ofSeconds(seconds, nanos); }
    public long nanos() { return seconds * 1000000000L + nanos; }
    public boolean isDateBased() { return ordinal() >= 7; }
    public boolean isTimeBased() { return ordinal() < 7; }
    public long between(Temporal a, Temporal b) { return a.until(b, this); }
    public String toString() { return name; }
}
