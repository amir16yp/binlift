package java.security;
public class ProtectionDomain {
    private final CodeSource source;
    public ProtectionDomain(CodeSource source) { this.source = source; }
    public CodeSource getCodeSource() { return source; }
}
