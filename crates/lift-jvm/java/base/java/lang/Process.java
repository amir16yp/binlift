package java.lang;
public abstract class Process {
    public abstract int waitFor() throws InterruptedException;
    public abstract void destroy();
    public abstract java.io.InputStream getInputStream();
}
