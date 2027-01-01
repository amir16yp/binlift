package javax.sound.midi;
public class SysexMessage extends MidiMessage {
    public static final int SYSTEM_EXCLUSIVE = 240, SPECIAL_SYSTEM_EXCLUSIVE = 247;
    public SysexMessage() { super(new byte[] {(byte) 240, (byte) 247}); }
    public SysexMessage(byte[] d, int n) throws InvalidMidiDataException { super(null); setMessage(d, n); }
    public void setMessage(byte[] d, int n) throws InvalidMidiDataException { super.setMessage(d, n); }
    public byte[] getData() { return java.util.Arrays.copyOfRange(data, 1, length); }
}
