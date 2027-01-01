package javax.sound.midi;
public interface Receiver extends AutoCloseable {
    void send(MidiMessage m, long time);
    void close();
}
