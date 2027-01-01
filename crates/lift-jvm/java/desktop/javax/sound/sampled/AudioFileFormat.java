package javax.sound.sampled;
public class AudioFileFormat {
    private final AudioFormat format;
    private final int frames;
    AudioFileFormat(AudioFormat format, int frames) { this.format = format; this.frames = frames; }
    public AudioFormat getFormat() { return format; }
    public int getFrameLength() { return frames; }
}
