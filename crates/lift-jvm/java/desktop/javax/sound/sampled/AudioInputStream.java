package javax.sound.sampled;
import java.io.*;
public class AudioInputStream extends InputStream {
    private final InputStream in;
    private final AudioFormat format;
    private final long frames;
    public AudioInputStream(InputStream in, AudioFormat format, long frames) { this.in = in; this.format = format; this.frames = frames; }
    public AudioFormat getFormat() { return format; }
    public long getFrameLength() { return frames; }
    public int read() throws IOException { return in.read(); }
    public int read(byte[] b, int off, int len) throws IOException { return in.read(b, off, len); }
    public int available() throws IOException { return in.available(); }
    public void close() throws IOException { in.close(); }
}
