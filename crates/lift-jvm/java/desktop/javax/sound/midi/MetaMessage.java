package javax.sound.midi;
public class MetaMessage extends MidiMessage {
    public static final int META = 255;
    private int type, header;
    public MetaMessage() { super(new byte[] {(byte) 255, 0}); header = 2; }
    public MetaMessage(int type, byte[] bytes, int n) throws InvalidMidiDataException { this(); setMessage(type, bytes, n); }
    public void setMessage(int type, byte[] bytes, int n) throws InvalidMidiDataException {
        if (type < 0 || type >= 128) throw new InvalidMidiDataException("Invalid meta event with type " + type);
        int size = 1;
        while (n >>> 7 * size != 0) size++;
        header = 2 + size;
        data = new byte[header + n];
        data[0] = (byte) 255;
        data[1] = (byte) type;
        for (int i = 0; i < size; i++) data[2 + i] = (byte) (n >>> 7 * (size - 1 - i) & 127 | (i < size - 1 ? 128 : 0));
        if (n > 0) System.arraycopy(bytes, 0, data, header, n);
        length = data.length;
        this.type = type;
    }
    public int getType() { return type; }
    public byte[] getData() { return java.util.Arrays.copyOfRange(data, header, length); }
}
