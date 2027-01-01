package java.nio.file;
final class Name implements Path {
    private final String p;
    Name(String p) { this.p = p; }
    public String toString() { return p; }
    public boolean equals(Object o) { return o instanceof Path && o.toString().equals(p); }
    public int hashCode() { return p.hashCode(); }
}
