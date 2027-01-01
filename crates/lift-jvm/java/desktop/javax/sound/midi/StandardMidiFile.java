package javax.sound.midi;
/** Reading of a Standard MIDI File. */
class StandardMidiFile {
    private final byte[] b;
    private int at;
    private StandardMidiFile(byte[] b) { this.b = b; }
    private int next() throws InvalidMidiDataException {
        if (at >= b.length) throw new InvalidMidiDataException("the MIDI file ends too soon");
        return b[at++] & 255;
    }
    private int number(int bytes) throws InvalidMidiDataException {
        int v = 0;
        for (int i = 0; i < bytes; i++) v = v << 8 | next();
        return v;
    }
    private int variable() throws InvalidMidiDataException {
        int v = 0, c;
        do { c = next(); v = v << 7 | c & 127; } while (c >= 128);
        return v;
    }
    private byte[] take(int n) throws InvalidMidiDataException {
        if (n < 0 || n > b.length - at) throw new InvalidMidiDataException("the MIDI file ends too soon");
        byte[] out = java.util.Arrays.copyOfRange(b, at, at + n);
        at += n;
        return out;
    }
    static Sequence read(byte[] bytes) throws InvalidMidiDataException {
        StandardMidiFile f = new StandardMidiFile(bytes);
        if (f.number(4) != 0x4d546864) throw new InvalidMidiDataException("not a MIDI file");
        int length = f.number(4);
        f.number(2);
        int tracks = f.number(2), division = f.number(2);
        f.at += length - 6;
        Sequence s = division < 0x8000 ? new Sequence(Sequence.PPQ, division)
            : new Sequence(-(byte) (division >> 8) == 29 ? Sequence.SMPTE_30DROP : -(byte) (division >> 8), division & 255);
        for (int i = 0; i < tracks && f.at + 8 <= bytes.length;) {
            int kind = f.number(4), n = f.number(4), end = Math.min(f.at + n, bytes.length);
            if (kind != 0x4d54726b) { f.at = end; continue; }
            i++;
            f.track(s.createTrack(), end);
            f.at = end;
        }
        return s;
    }
    private void track(Track t, int end) throws InvalidMidiDataException {
        long tick = 0;
        int running = 0;
        while (at < end) {
            tick += variable();
            int status = next();
            if (status < 128) {
                if (running == 0) throw new InvalidMidiDataException("no status byte");
                at--;
                status = running;
            }
            if (status == 255) {
                int type = next();
                byte[] data = take(variable());
                t.add(new MidiEvent(new MetaMessage(type, data, data.length), tick));
            } else if (status == 240 || status == 247) {
                byte[] data = take(variable()), all = new byte[data.length + 1];
                all[0] = (byte) status;
                System.arraycopy(data, 0, all, 1, data.length);
                t.add(new MidiEvent(new SysexMessage(all, all.length), tick));
            } else {
                running = status < 240 ? status : 0;
                int high = status & 0xf0;
                int a = next(), c = high == 0xc0 || high == 0xd0 ? 0 : next();
                t.add(new MidiEvent(new ShortMessage(status, a, c), tick));
            }
        }
    }
}
