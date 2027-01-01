package java.lang;
/** A lifted program starts no others. */
public final class ProcessBuilder {
    public ProcessBuilder(java.util.List<String> command) {}
    public ProcessBuilder(String... command) {}
    public ProcessBuilder inheritIO() { return this; }
    public Process start() throws java.io.IOException { throw new java.io.IOException("starting programs is not supported"); }
}
