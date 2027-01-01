package java.util;
import java.time.*;
import java.time.format.DateTimeFormatter;
public class Date implements Comparable<Date> {
    private long time;
    public Date() { time = System.currentTimeMillis(); }
    public Date(long t) { time = t; }
    public long getTime() { return time; }
    public void setTime(long t) { time = t; }
    public boolean before(Date d) { return time < d.time; }
    public boolean after(Date d) { return time > d.time; }
    public int compareTo(Date d) { return Long.compare(time, d.time); }
    public boolean equals(Object o) { return o instanceof Date && ((Date) o).time == time; }
    public int hashCode() { return (int) (time ^ (time >>> 32)); }
    public Instant toInstant() { return Instant.ofEpochMilli(time); }
    public static Date from(Instant i) { return new Date(i.toEpochMilli()); }
    public String toString() { return DateTimeFormatter.ofPattern("EEE MMM dd HH:mm:ss z yyyy").format(toInstant().atZone(ZoneId.systemDefault())); }
}
