package javax.sound.midi;
public interface MidiChannel {
    void noteOn(int note, int velocity);
    void noteOff(int note, int velocity);
    void noteOff(int note);
    void programChange(int program);
    void programChange(int bank, int program);
    int getProgram();
    void controlChange(int controller, int value);
    int getController(int controller);
    void setPitchBend(int bend);
    int getPitchBend();
    void allNotesOff();
    void allSoundOff();
    void setMute(boolean mute);
    boolean getMute();
}
