package javax.sound.sampled;
public class AudioFormat {
    private final float rate;
    private final int bits, channels;
    private final boolean signed, big;
    public AudioFormat(float rate, int bits, int channels, boolean signed, boolean bigEndian) {
        this.rate = rate; this.bits = bits; this.channels = channels; this.signed = signed; big = bigEndian;
    }
    public float getSampleRate() { return rate; }
    public float getFrameRate() { return rate; }
    public int getSampleSizeInBits() { return bits; }
    public int getChannels() { return channels; }
    public int getFrameSize() { return (bits + 7) / 8 * channels; }
    public boolean isBigEndian() { return big; }
    boolean signed() { return signed; }
    /** As the host takes it: 16 bits, signed. */
    short[] convert(byte[] b, int off, int len) {
        int each = (bits + 7) / 8;
        short[] out = new short[len / each];
        for (int i = 0; i < out.length; i++) {
            int at = off + i * each;
            if (each == 1) out[i] = (short) ((signed ? b[at] : (b[at] & 255) - 128) << 8);
            else {
                int high = big ? at : at + each - 1, low = big ? at + 1 : at + each - 2;
                int v = (b[high] & 255) << 8 | b[low] & 255;
                out[i] = (short) (signed ? v : v - 32768);
            }
        }
        return out;
    }
}
