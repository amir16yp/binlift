package javax.sound.sampled;
public interface Clip extends DataLine {
    int LOOP_CONTINUOUSLY = -1;
    void open(AudioInputStream in) throws LineUnavailableException, java.io.IOException;
    void open(AudioFormat f, byte[] data, int off, int len) throws LineUnavailableException;
    void loop(int times);
    void setFramePosition(int frame);
    void setMicrosecondPosition(long at);
    int getFrameLength();
    long getMicrosecondLength();
}
