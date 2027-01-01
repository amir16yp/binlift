package javax.sound.sampled;
import java.io.*;
import java.net.URL;
/** WAV files of whole numbers, and compressed sound through the host. */
public class AudioSystem {
    public static AudioInputStream getAudioInputStream(File f) throws IOException, UnsupportedAudioFileException {
        return getAudioInputStream(new FileInputStream(f));
    }
    public static AudioInputStream getAudioInputStream(URL u) throws IOException, UnsupportedAudioFileException {
        return getAudioInputStream(u.openStream());
    }
    public static AudioInputStream getAudioInputStream(InputStream in) throws IOException, UnsupportedAudioFileException {
        if (in instanceof AudioInputStream) return (AudioInputStream) in;
        byte[] b = in.readAllBytes();
        if (b.length < 12 || b[0] != 'R' || b[1] != 'I' || b[8] != 'W') return compressed(b);
        int channels = 0, rate = 0, bits = 0;
        for (int at = 12; at + 8 <= b.length;) {
            int n = (int) le(b, at + 4, 4);
            if (b[at] == 'f' && b[at + 1] == 'm') {
                int kind = (int) le(b, at + 8, 2);
                if (kind != 1 && kind != 0xfffe) throw new UnsupportedAudioFileException("compressed WAV is not supported");
                channels = (int) le(b, at + 10, 2);
                rate = (int) le(b, at + 12, 4);
                bits = (int) le(b, at + 22, 2);
            } else if (b[at] == 'd' && b[at + 1] == 'a' && channels > 0) {
                int length = Math.min(n < 0 ? b.length : n, b.length - at - 8);
                AudioFormat f = new AudioFormat(rate, bits, channels, bits > 8, false);
                return new AudioInputStream(new ByteArrayInputStream(b, at + 8, length), f, length / f.getFrameSize());
            }
            at += 8 + n + (n & 1);
        }
        throw new UnsupportedAudioFileException("no sound in the file");
    }
    /* MP3 and whatever else the host can decode, as 16-bit samples. */
    private static native short[] decode(byte[] bytes, int[] rateAndChannels);
    private static AudioInputStream compressed(byte[] b) throws UnsupportedAudioFileException {
        int[] how = new int[2];
        short[] samples = decode(b, how);
        if (samples == null) throw new UnsupportedAudioFileException("File of unsupported format");
        byte[] out = new byte[samples.length * 2];
        for (int i = 0; i < samples.length; i++) { out[i * 2] = (byte) samples[i]; out[i * 2 + 1] = (byte) (samples[i] >> 8); }
        AudioFormat f = new AudioFormat(how[0], 16, how[1], true, false);
        return new AudioInputStream(new ByteArrayInputStream(out), f, samples.length / how[1]);
    }
    private static long le(byte[] b, int at, int n) {
        long v = 0;
        for (int i = n - 1; i >= 0; i--) v = v << 8 | b[at + i] & 255;
        return v;
    }
    public static AudioFileFormat getAudioFileFormat(URL u) throws IOException, UnsupportedAudioFileException {
        AudioInputStream in = getAudioInputStream(u);
        return new AudioFileFormat(in.getFormat(), (int) in.getFrameLength());
    }
    /* There is an output, which takes anything, and no input. */
    public static Line.Info[] getSourceLineInfo(Line.Info info) { return new Line.Info[] {info}; }
    public static Line.Info[] getTargetLineInfo(Line.Info info) { return new Line.Info[0]; }
    public static boolean isLineSupported(Line.Info info) { return info.kind() == Clip.class || info.kind() == SourceDataLine.class; }
    public static Clip getClip() throws LineUnavailableException { return new Sound(); }
    public static SourceDataLine getSourceDataLine(AudioFormat f) throws LineUnavailableException { return new Stream(f); }
    public static Line getLine(Line.Info info) throws LineUnavailableException {
        if (info instanceof DataLine.Info && ((DataLine.Info) info).kind() == Clip.class) return new Sound();
        return new Stream(info instanceof DataLine.Info ? ((DataLine.Info) info).format() : null);
    }
}
