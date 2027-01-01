package javax.sound.sampled;
final class Sound extends Voice implements Clip {
    private short[] samples;
    private int frames, position;
    private long started;
    private boolean running;
    public void open() {}
    public void open(AudioInputStream in) throws java.io.IOException {
        byte[] b = in.readAllBytes();
        try { open(in.getFormat(), b, 0, b.length); } catch (LineUnavailableException e) {}
    }
    public void open(AudioFormat f, byte[] data, int off, int len) throws LineUnavailableException {
        samples = f.convert(data, off, len);
        frames = samples.length / f.getChannels();
        ready(f);
    }
    private void play(int loops) {
        if (voice < 0 || running) return;
        if (position >= frames) return;
        running = true;
        queue(voice, samples, position, frames - position, loops, volume());
        started = System.currentTimeMillis();
        tell(LineEvent.Type.START);
        if (loops != 0) return;
        long length = (long) ((frames - position) * 1000L / format.getSampleRate());
        long mine = started;
        Thread t = new Thread(() -> {
            try { Thread.sleep(length); } catch (InterruptedException e) {}
            if (running && started == mine) { running = false; position = frames; tell(LineEvent.Type.STOP); }
        });
        t.setDaemon(true);
        if (!listeners.isEmpty()) t.start();
    }
    private void finished() {
        if (running && System.currentTimeMillis() - started >= (frames - position) * 1000L / format.getSampleRate() && pending(voice) == 0) {
            running = false;
            position = frames;
        }
    }
    public void start() { if (running) finished(); play(0); }
    public void loop(int times) { stop(); play(times); }
    public void stop() {
        if (voice < 0) return;
        if (running) {
            running = false;
            position = (int) Math.min(frames, position + (System.currentTimeMillis() - started) * (long) format.getSampleRate() / 1000);
            stop(voice, false);
            tell(LineEvent.Type.STOP);
        }
    }
    public boolean isRunning() { if (running) finished(); return running; }
    public void setFramePosition(int frame) {
        boolean was = running;
        stop();
        position = Math.max(0, Math.min(frame, frames));
        if (was) start();
    }
    public void setMicrosecondPosition(long at) { setFramePosition((int) (at * (long) format.getSampleRate() / 1000000)); }
    public int getFrameLength() { return frames; }
    public long getMicrosecondLength() { return (long) (frames * 1000000L / format.getSampleRate()); }
    public void drain() { while (isRunning()) try { Thread.sleep(5); } catch (InterruptedException e) { return; } }
    public void flush() {}
}
