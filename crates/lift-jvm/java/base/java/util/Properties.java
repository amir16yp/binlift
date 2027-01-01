package java.util;
public class Properties extends Hashtable<Object, Object> {
    public String getProperty(String k) { Object v = get(k); return v == null ? null : v.toString(); }
    public String getProperty(String k, String other) { String v = getProperty(k); return v != null ? v : other; }
    public Object setProperty(String k, String v) { return put(k, v); }
    public void load(java.io.InputStream in) throws java.io.IOException {
        java.io.BufferedReader r = new java.io.BufferedReader(new java.io.InputStreamReader(in));
        for (String line; (line = r.readLine()) != null;) {
            line = line.trim();
            if (line.isEmpty() || line.charAt(0) == '#' || line.charAt(0) == '!') continue;
            int i = 0;
            while (i < line.length() && "=: \t".indexOf(line.charAt(i)) < 0) i++;
            int v = i;
            while (v < line.length() && (line.charAt(v) == ' ' || line.charAt(v) == '\t')) v++;
            if (v < line.length() && (line.charAt(v) == '=' || line.charAt(v) == ':')) v++;
            put(line.substring(0, i), line.substring(v).trim());
        }
    }
    public void store(java.io.OutputStream out, String comment) throws java.io.IOException {
        StringBuilder b = new StringBuilder();
        if (comment != null) b.append('#').append(comment).append('\n');
        for (Map.Entry<Object, Object> e : entrySet()) b.append(e.getKey()).append('=').append(e.getValue()).append('\n');
        out.write(b.toString().getBytes());
        out.flush();
    }
}
