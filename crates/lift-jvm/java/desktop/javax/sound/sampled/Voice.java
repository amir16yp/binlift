package javax.sound.sampled;
/** The host's player of one line. */
abstract class Voice implements DataLine {
    static native int open(int rate, int channels);
    static native void queue(int voice, short[] samples, int from, int frames, int loops, float volume);
    static native void stop(int voice, boolean close);
    static native int pending(int voice);
    int voice = -1;
    float gain;
    AudioFormat format;
    final java.util.ArrayList<LineListener> listeners = new java.util.ArrayList<>();
    public boolean isOpen() { return voice >= 0; }
    public void addLineListener(LineListener l) { listeners.add(l); }
    void tell(LineEvent.Type t) { for (LineListener l : listeners) l.update(new LineEvent(this, t)); }
    void ready(AudioFormat f) {
        format = f;
        voice = open((int) f.getSampleRate(), f.getChannels());
        tell(LineEvent.Type.OPEN);
    }
    float volume() { return (float) Math.pow(10, gain / 20); }
    public boolean isControlSupported(Control.Type t) { return t == FloatControl.Type.MASTER_GAIN; }
    public Control getControl(Control.Type t) {
        if (t != FloatControl.Type.MASTER_GAIN) throw new IllegalArgumentException("Unsupported control type: " + t);
        return new FloatControl() {
            public float getValue() { return gain; }
            public void setValue(float v) { gain = v; }
        };
    }
    public void close() {
        if (voice >= 0) { stop(voice, true); voice = -1; tell(LineEvent.Type.CLOSE); }
    }
}
