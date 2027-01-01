package javax.sound.midi;
/** The host's General MIDI synthesizer: CoreAudio's, or oscillators in a browser. */
final class HostSynthesizer implements Synthesizer {
    static native void send(int status, int first, int second);
    private boolean open;
    private final MidiChannel[] channels = new MidiChannel[16];
    HostSynthesizer() { for (int i = 0; i < 16; i++) channels[i] = new Channel(i); }
    static void message(MidiMessage m) {
        if (m instanceof ShortMessage && m.getStatus() < 240) {
            ShortMessage s = (ShortMessage) m;
            send(s.getStatus(), s.getData1(), s.getData2());
        }
    }
    public void open() { open = true; }
    public boolean isOpen() { return open; }
    public void close() {
        if (open) for (MidiChannel c : channels) c.allSoundOff();
        open = false;
    }
    public MidiChannel[] getChannels() { return channels.clone(); }
    public Soundbank getDefaultSoundbank() { return null; }
    public Instrument[] getAvailableInstruments() { return new Instrument[0]; }
    public boolean loadInstrument(Instrument i) { return false; }
    public boolean loadAllInstruments(Soundbank s) { return false; }
    public Receiver getReceiver() {
        return new Receiver() {
            public void send(MidiMessage m, long time) { message(m); }
            public void close() {}
        };
    }
    public Transmitter getTransmitter() throws MidiUnavailableException { throw new MidiUnavailableException("a synthesizer transmits nothing"); }

    private static final class Channel implements MidiChannel {
        private final int n;
        private int program, bend = 8192;
        private boolean muted;
        private final int[] controls = new int[128];
        Channel(int n) { this.n = n; }
        public void noteOn(int note, int velocity) { if (!muted) send(0x90 | n, note & 127, velocity & 127); }
        public void noteOff(int note, int velocity) { send(0x80 | n, note & 127, velocity & 127); }
        public void noteOff(int note) { noteOff(note, 64); }
        public void programChange(int p) { program = p & 127; send(0xc0 | n, program, 0); }
        public void programChange(int bank, int p) { controlChange(0, bank >> 7); controlChange(32, bank & 127); programChange(p); }
        public int getProgram() { return program; }
        public void controlChange(int c, int v) { controls[c & 127] = v & 127; send(0xb0 | n, c & 127, v & 127); }
        public int getController(int c) { return controls[c & 127]; }
        public void setPitchBend(int b) { bend = b & 16383; send(0xe0 | n, bend & 127, bend >> 7); }
        public int getPitchBend() { return bend; }
        public void allNotesOff() { send(0xb0 | n, 123, 0); }
        public void allSoundOff() { send(0xb0 | n, 120, 0); }
        public void setMute(boolean m) { muted = m; if (m) allSoundOff(); }
        public boolean getMute() { return muted; }
    }
}
