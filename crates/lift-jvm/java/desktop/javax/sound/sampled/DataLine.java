package javax.sound.sampled;
public interface DataLine extends Line {
    class Info extends Line.Info {
        private final AudioFormat format;
        public Info(Class<?> k) { super(k); format = null; }
        public Info(Class<?> k, AudioFormat f) { super(k); format = f; }
        AudioFormat format() { return format; }
        public AudioFormat[] getFormats() { return format == null ? new AudioFormat[0] : new AudioFormat[] {format}; }
    }
    void start();
    void stop();
    boolean isRunning();
    default boolean isActive() { return isRunning(); }
    void drain();
    void flush();
}
