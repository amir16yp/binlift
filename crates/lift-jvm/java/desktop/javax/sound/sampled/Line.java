package javax.sound.sampled;
public interface Line extends AutoCloseable {
    class Info {
        private final Class<?> kind;
        public Info(Class<?> k) { kind = k; }
        Class<?> kind() { return kind; }
        public Class<?> getLineClass() { return kind; }
    }
    void open() throws LineUnavailableException;
    void close();
    boolean isOpen();
    default void addLineListener(LineListener l) {}
    default Control getControl(Control.Type t) { throw new IllegalArgumentException("Unsupported control type: " + t); }
    default boolean isControlSupported(Control.Type t) { return false; }
}
