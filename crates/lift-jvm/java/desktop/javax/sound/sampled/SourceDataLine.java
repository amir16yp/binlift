package javax.sound.sampled;
public interface SourceDataLine extends DataLine {
    void open(AudioFormat f) throws LineUnavailableException;
    void open(AudioFormat f, int bufferSize) throws LineUnavailableException;
    int write(byte[] b, int off, int len);
    int available();
    int getBufferSize();
}
