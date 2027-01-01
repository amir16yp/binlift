package java.nio.file;
public interface Path {
    static Path of(String first, String... more) {
        String p = first;
        for (String m : more) p = p + "/" + m;
        return new Name(p);
    }
    default java.io.File toFile() { return new java.io.File(toString()); }
    default Path resolve(String o) { return o.startsWith("/") ? new Name(o) : new Name(toString().isEmpty() ? o : toString() + "/" + o); }
    default Path resolve(Path o) { return resolve(o.toString()); }
    default Path getFileName() { return new Name(toFile().getName()); }
    default Path getParent() { String p = toFile().getParent(); return p == null ? null : new Name(p); }
    default Path toAbsolutePath() { return new Name(toFile().getAbsolutePath()); }
    /* `other` from here, for paths that share their start or lead up from it. */
    default Path relativize(Path other) {
        String[] a = toString().split("/"), b = other.toString().split("/");
        int n = toString().isEmpty() ? 0 : a.length, same = 0;
        while (same < n && same < b.length && a[same].equals(b[same])) same++;
        StringBuilder out = new StringBuilder();
        for (int i = same; i < n; i++) out.append(out.length() > 0 ? "/" : "").append("..");
        for (int i = same; i < b.length; i++) out.append(out.length() > 0 ? "/" : "").append(b[i]);
        return new Name(out.toString());
    }
}
