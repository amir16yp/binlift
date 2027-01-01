package javax.sound.midi;
public class ShortMessage extends MidiMessage {
    public static final int NOTE_OFF = 128, NOTE_ON = 144, POLY_PRESSURE = 160, CONTROL_CHANGE = 176, PROGRAM_CHANGE = 192, CHANNEL_PRESSURE = 208, PITCH_BEND = 224;
    public static final int START = 250, CONTINUE = 251, STOP = 252, TIMING_CLOCK = 248, ACTIVE_SENSING = 254, SYSTEM_RESET = 255;
    public ShortMessage() { super(new byte[] {(byte) 144, 64, 127}); }
    public ShortMessage(int status) throws InvalidMidiDataException { super(null); setMessage(status); }
    public ShortMessage(int status, int a, int b) throws InvalidMidiDataException { super(null); setMessage(status, a, b); }
    public ShortMessage(int command, int channel, int a, int b) throws InvalidMidiDataException { super(null); setMessage(command, channel, a, b); }
    protected ShortMessage(byte[] d) { super(d); }
    private static int size(int status) {
        int high = status & 0xf0;
        if (high == 0xc0 || high == 0xd0 || status == 0xf1 || status == 0xf3) return 2;
        return status >= 0xf4 ? 1 : 3;
    }
    public void setMessage(int status) throws InvalidMidiDataException { setMessage(status, 0, 0); }
    public void setMessage(int status, int a, int b) throws InvalidMidiDataException {
        if (status < 128 || status > 255) throw new InvalidMidiDataException("status out of range: " + status);
        int n = size(status);
        if ((n > 1 && (a < 0 || a > 127)) || (n > 2 && (b < 0 || b > 127))) throw new InvalidMidiDataException("data out of range");
        byte[] d = new byte[n];
        d[0] = (byte) status;
        if (n > 1) d[1] = (byte) a;
        if (n > 2) d[2] = (byte) b;
        data = d;
        length = n;
    }
    public void setMessage(int command, int channel, int a, int b) throws InvalidMidiDataException {
        if (command < 128 || command >= 240 || channel < 0 || channel > 15) throw new InvalidMidiDataException("command or channel out of range");
        setMessage(command & 0xf0 | channel, a, b);
    }
    public int getChannel() { return getStatus() & 15; }
    public int getCommand() { return getStatus() & 0xf0; }
    public int getData1() { return length > 1 ? data[1] & 255 : 0; }
    public int getData2() { return length > 2 ? data[2] & 255 : 0; }
}
