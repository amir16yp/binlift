package javax.sound.midi;
public abstract class MidiMessage implements Cloneable {
    protected byte[] data;
    protected int length;
    protected MidiMessage(byte[] data) { this.data = data; length = data == null ? 0 : data.length; }
    protected void setMessage(byte[] d, int n) throws InvalidMidiDataException { data = java.util.Arrays.copyOf(d, n); length = n; }
    public byte[] getMessage() { return java.util.Arrays.copyOf(data, length); }
    public int getStatus() { return length > 0 ? data[0] & 255 : 0; }
    public int getLength() { return length; }
}
