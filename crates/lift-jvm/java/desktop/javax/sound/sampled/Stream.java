package javax.sound.sampled;
final class Stream extends Voice implements SourceDataLine {
    private boolean running;
    private int buffer = 16384;
    Stream(AudioFormat f) { format = f; }
    public void open() throws LineUnavailableException { ready(format); }
    public void open(AudioFormat f) { ready(f); }
    public void open(AudioFormat f, int size) { buffer = size; ready(f); }
    public void start() { running = true; }
    public void stop() { running = false; if (voice >= 0) stop(voice, false); }
    public boolean isRunning() { return running; }
    public int getBufferSize() { return buffer; }
    public int available() { return Math.max(0, buffer - pending(voice) * format.getFrameSize()); }
    /** Blocks while more than a buffer is waiting to be heard. */
    public int write(byte[] b, int off, int len) {
        if (voice < 0) return 0;
        short[] s = format.convert(b, off, len);
        queue(voice, s, 0, s.length / format.getChannels(), 0, volume());
        while (pending(voice) * format.getFrameSize() > buffer)
            try { Thread.sleep(2); } catch (InterruptedException e) { break; }
        return len;
    }
    public void drain() { while (voice >= 0 && pending(voice) > 0) try { Thread.sleep(2); } catch (InterruptedException e) { return; } }
    public void flush() { if (voice >= 0) stop(voice, false); }
}
