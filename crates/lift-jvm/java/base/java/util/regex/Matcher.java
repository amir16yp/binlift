package java.util.regex;
public final class Matcher {
    private final Pattern pattern;
    final String text;
    int to;
    boolean whole, lines;
    final int[] groups, starts, counts, places;
    private int from, appended;
    private boolean found;

    Matcher(Pattern p, String t) {
        pattern = p;
        text = t;
        to = t.length();
        lines = (p.flags & Pattern.MULTILINE) != 0;
        groups = new int[p.groups * 2];
        starts = new int[p.groups];
        counts = new int[p.loops];
        places = new int[p.loops];
    }
    private boolean at(int i) {
        java.util.Arrays.fill(groups, -1);
        groups[0] = i;
        return found = pattern.first.match(this, i);
    }
    public boolean matches() { whole = true; boolean ok = at(0); whole = false; return ok; }
    public boolean lookingAt() { return at(0); }
    public boolean find() {
        for (int i = from; i <= to; i++)
            if (at(i)) {
                from = groups[1] == groups[0] ? groups[1] + 1 : groups[1];
                return true;
            }
        from = to + 1;
        return false;
    }
    public boolean find(int start) { from = start; return find(); }
    public Matcher reset() { from = appended = 0; found = false; return this; }
    private void need() { if (!found) throw new IllegalStateException("No match found"); }
    public int start() { need(); return groups[0]; }
    public int end() { need(); return groups[1]; }
    public int start(int g) { need(); return groups[g * 2]; }
    public int end(int g) { need(); return groups[g * 2 + 1]; }
    public int groupCount() { return pattern.groups - 1; }
    public String group() { return group(0); }
    public String group(int g) { need(); return groups[g * 2] < 0 ? null : text.substring(groups[g * 2], groups[g * 2 + 1]); }
    private void expand(StringBuilder out, String with) {
        for (int i = 0; i < with.length(); i++) {
            char c = with.charAt(i);
            if (c == '\\') out.append(with.charAt(++i));
            else if (c == '$') { String g = group(with.charAt(++i) - '0'); if (g != null) out.append(g); }
            else out.append(c);
        }
    }
    private String replace(String with, boolean all) {
        reset();
        StringBuilder out = new StringBuilder();
        int last = 0;
        while (find()) {
            out.append(text.substring(last, start()));
            expand(out, with);
            last = end();
            if (!all) break;
        }
        return out.append(text.substring(last)).toString();
    }
    public String replaceAll(String with) { return replace(with, true); }
    public String replaceFirst(String with) { return replace(with, false); }
    public String replaceAll(java.util.function.Function<Matcher, String> f) {
        reset();
        StringBuilder out = new StringBuilder();
        int last = 0;
        while (find()) { out.append(text.substring(last, start())); expand(out, f.apply(this)); last = end(); }
        return out.append(text.substring(last)).toString();
    }
    public Matcher appendReplacement(StringBuilder out, String with) {
        out.append(text.substring(appended, start()));
        expand(out, with);
        appended = end();
        return this;
    }
    public StringBuilder appendTail(StringBuilder out) { return out.append(text.substring(appended)); }
    public static String quoteReplacement(String s) { return s.replace("\\", "\\\\").replace("$", "\\$"); }
}
