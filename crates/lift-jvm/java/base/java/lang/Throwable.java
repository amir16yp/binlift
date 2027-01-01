package java.lang;
public class Throwable implements java.io.Serializable {
    private String message;
    private Throwable cause;
    private String trace;
    public Throwable() { trace = trace(); }
    public Throwable(String m) { this(); message = m; }
    public Throwable(String m, Throwable c) { this(); message = m; cause = c; }
    public Throwable(Throwable c) { this(); cause = c; message = c == null ? null : c.toString(); }
    private static native String trace();
    public String getMessage() { return message; }
    public Throwable getCause() { return cause; }
    public final void addSuppressed(Throwable t) {}
    public StackTraceElement[] getStackTrace() { return new StackTraceElement[0]; }
    public String toString() { return message == null ? getClass().getName() : getClass().getName() + ": " + message; }
    public Throwable fillInStackTrace() { trace = trace(); return this; }
    public Throwable initCause(Throwable c) { cause = c; return this; }
    public String getLocalizedMessage() { return getMessage(); }
    public void printStackTrace() {
        System.err.println(this);
        if (trace != null) System.err.print(trace);
        if (cause != null) { System.err.print("Caused by: "); cause.printStackTrace(); }
    }
    public void printStackTrace(java.io.PrintStream out) { out.print(report()); }
    public void printStackTrace(java.io.PrintWriter out) { out.print(report()); }
    private String report() { return this + "\n" + (trace == null ? "" : trace) + (cause == null ? "" : "Caused by: " + cause.report()); }
}
