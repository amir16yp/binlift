package javax.sound.midi;
public interface Synthesizer extends MidiDevice {
    MidiChannel[] getChannels();
    Soundbank getDefaultSoundbank();
    Instrument[] getAvailableInstruments();
    boolean loadInstrument(Instrument i);
    boolean loadAllInstruments(Soundbank s);
}
