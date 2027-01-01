package javax.sound.midi;
public interface Sequencer extends MidiDevice {
    int LOOP_CONTINUOUSLY = -1;
    void setSequence(Sequence s) throws InvalidMidiDataException;
    void setSequence(java.io.InputStream in) throws java.io.IOException, InvalidMidiDataException;
    Sequence getSequence();
    void start();
    void stop();
    boolean isRunning();
    void setLoopCount(int count);
    int getLoopCount();
    float getTempoInBPM();
    void setTempoInBPM(float bpm);
    float getTempoFactor();
    void setTempoFactor(float f);
    long getTickLength();
    long getTickPosition();
    void setTickPosition(long tick);
    long getMicrosecondLength();
    long getMicrosecondPosition();
    void setMicrosecondPosition(long at);
    boolean addMetaEventListener(MetaEventListener l);
    void removeMetaEventListener(MetaEventListener l);
}
