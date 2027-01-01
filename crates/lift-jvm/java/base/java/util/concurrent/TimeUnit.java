package java.util.concurrent;
public enum TimeUnit {
    NANOSECONDS(1), MICROSECONDS(1000), MILLISECONDS(1000000), SECONDS(1000000000L), MINUTES(60000000000L), HOURS(3600000000000L), DAYS(86400000000000L);
    private final long nanos;
    TimeUnit(long n) { nanos = n; }
    public long toNanos(long v) { return v * nanos; }
    public long toMillis(long v) { return toNanos(v) / 1000000; }
    public long toSeconds(long v) { return toNanos(v) / 1000000000L; }
    public long convert(long v, TimeUnit from) { return from.toNanos(v) / nanos; }
    public void sleep(long v) throws InterruptedException { Thread.sleep(toMillis(v)); }
}
