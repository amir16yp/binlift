package javax.sound.midi;
import java.io.*;
public class MidiSystem {
    public static Synthesizer getSynthesizer() throws MidiUnavailableException { return new HostSynthesizer(); }
    public static Sequencer getSequencer() throws MidiUnavailableException { return new HostSequencer(true); }
    public static Sequencer getSequencer(boolean connected) throws MidiUnavailableException { return new HostSequencer(connected); }
    public static Receiver getReceiver() throws MidiUnavailableException { return new HostSynthesizer().getReceiver(); }
    public static Sequence getSequence(InputStream in) throws InvalidMidiDataException, IOException { return StandardMidiFile.read(in.readAllBytes()); }
    public static Sequence getSequence(File f) throws InvalidMidiDataException, IOException {
        try (InputStream in = new FileInputStream(f)) { return getSequence(in); }
    }
    public static Sequence getSequence(java.net.URL u) throws InvalidMidiDataException, IOException { return getSequence(u.openStream()); }
}
