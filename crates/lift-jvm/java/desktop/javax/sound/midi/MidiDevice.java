package javax.sound.midi;
public interface MidiDevice extends AutoCloseable {
    void open() throws MidiUnavailableException;
    void close();
    boolean isOpen();
    Receiver getReceiver() throws MidiUnavailableException;
    Transmitter getTransmitter() throws MidiUnavailableException;
}
