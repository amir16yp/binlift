package java.time;
public final class ZoneOffset extends ZoneId implements Comparable<ZoneOffset> {
    private final int seconds;
    public static final ZoneOffset UTC = new ZoneOffset(0);
    private ZoneOffset(int s) { super(name(s)); seconds = s; }
    private static String name(int s) {
        if (s == 0) return "Z";
        int a = Math.abs(s), h = a / 3600, m = a / 60 % 60, sec = a % 60;
        return (s < 0 ? "-" : "+") + (h < 10 ? "0" : "") + h + (m < 10 ? ":0" : ":") + m + (sec != 0 ? (sec < 10 ? ":0" : ":") + sec : "");
    }
    public static ZoneOffset ofTotalSeconds(int s) { return s == 0 ? UTC : new ZoneOffset(s); }
    public static ZoneOffset ofHours(int h) { return ofTotalSeconds(h * 3600); }
    public static ZoneOffset ofHoursMinutes(int h, int m) { return ofTotalSeconds(h * 3600 + m * 60); }
    public static ZoneOffset of(String id) {
        if (id.equals("Z")) return UTC;
        String d = id.substring(1).replace(":", "");
        if (d.length() < 2) d = "0" + d;
        int s = Integer.parseInt(d.substring(0, 2)) * 3600 + (d.length() >= 4 ? Integer.parseInt(d.substring(2, 4)) * 60 : 0) + (d.length() >= 6 ? Integer.parseInt(d.substring(4, 6)) : 0);
        return ofTotalSeconds(id.charAt(0) == '-' ? -s : s);
    }
    public int getTotalSeconds() { return seconds; }
    ZoneOffset offsetAt(long epochSecond) { return this; }
    public int compareTo(ZoneOffset o) { return o.seconds - seconds; }
}
