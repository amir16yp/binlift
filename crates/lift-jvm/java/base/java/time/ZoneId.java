package java.time;
public class ZoneId {
    final String id;
    ZoneId(String id) { this.id = id; }
    /* The host's offset from UTC at a moment, in seconds, or MIN_VALUE for a zone it does not know. */
    private static native int offset(String zone, long epochSecond);
    private static native String systemName();
    public static ZoneId of(String id) {
        if (id.equals("Z")) return ZoneOffset.UTC;
        if (id.startsWith("+") || id.startsWith("-")) return ZoneOffset.of(id);
        if (id.equals("UTC") || id.equals("GMT")) return new ZoneId(id);
        if (offset(id, 0) == Integer.MIN_VALUE) throw new DateTimeException("Unknown time-zone ID: " + id);
        return new ZoneId(id);
    }
    public static ZoneId systemDefault() { return new ZoneId(systemName()); }
    ZoneOffset offsetAt(long epochSecond) {
        return ZoneOffset.ofTotalSeconds(id.equals("UTC") || id.equals("GMT") ? 0 : offset(id, epochSecond));
    }
    public String getId() { return id; }
    public boolean equals(Object o) { return o instanceof ZoneId && ((ZoneId) o).id.equals(id); }
    public int hashCode() { return id.hashCode(); }
    public String toString() { return id; }
}
