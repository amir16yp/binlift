package javax.sound.midi;
/** Plays a sequence from a thread of its own. */
final class HostSequencer implements Sequencer {
    private Sequence sequence;
    private java.util.ArrayList<MidiEvent> events;
    private boolean open, running;
    private int loops, generation, next;
    private long tick;
    private long since;
    private float tempo = 500000, factor = 1;
    private Receiver out;
    private final java.util.ArrayList<MetaEventListener> listeners = new java.util.ArrayList<>();
    HostSequencer(boolean connected) {
        if (connected) out = new HostSynthesizer().getReceiver();
    }
    public void open() { open = true; }
    public boolean isOpen() { return open; }
    public void close() { stop(); open = false; }
    public Receiver getReceiver() throws MidiUnavailableException { throw new MidiUnavailableException("this sequencer does not record"); }
    public Transmitter getTransmitter() {
        return new Transmitter() {
            public void setReceiver(Receiver r) { out = r; }
            public Receiver getReceiver() { return out; }
            public void close() {}
        };
    }
    public void setSequence(Sequence s) {
        stop();
        sequence = s;
        events = s == null ? null : s.merged();
        tempo = 500000;
        tick = 0;
        next = 0;
    }
    public void setSequence(java.io.InputStream in) throws java.io.IOException, InvalidMidiDataException { setSequence(MidiSystem.getSequence(in)); }
    public Sequence getSequence() { return sequence; }
    private double microsPerTick() {
        if (sequence.getDivisionType() != Sequence.PPQ) return 1000000.0 / (sequence.getDivisionType() * sequence.getResolution()) / factor;
        return tempo / sequence.getResolution() / factor;
    }
    public boolean isRunning() { return running; }
    public void start() {
        if (!open) throw new IllegalStateException("sequencer not open");
        if (sequence == null || running) return;
        running = true;
        int mine = ++generation;
        since = System.nanoTime();
        Thread t = new Thread(() -> play(mine));
        t.setDaemon(true);
        t.start();
    }
    private void play(int mine) {
        int left = loops;
        double due = System.nanoTime() / 1000.0;
        while (running && generation == mine) {
            if (next >= events.size()) {
                if (left == 0) break;
                if (left > 0) left--;
                next = 0;
                tick = 0;
                if (sequence.getTickLength() == 0) break;
                continue;
            }
            MidiEvent e = events.get(next);
            due += (e.getTick() - tick) * microsPerTick();
            tick = e.getTick();
            long wait = (long) (due - System.nanoTime() / 1000.0);
            if (wait > 1000) {
                try { Thread.sleep(wait / 1000); } catch (InterruptedException x) { break; }
                if (!running || generation != mine) return;
            }
            since = System.nanoTime();
            next++;
            MidiMessage m = e.getMessage();
            int t = Sequence.tempo(m);
            if (t >= 0) tempo = t;
            if (m instanceof MetaMessage) {
                /* The end of each track but the last to end is not the sequence's. */
                if (((MetaMessage) m).getType() == 47) {
                    if (next < events.size()) continue;
                    if (left != 0) continue;
                    running = false;
                }
                for (MetaEventListener l : listeners) l.meta((MetaMessage) m);
            } else if (out != null) out.send(m, -1);
        }
        if (generation == mine) running = false;
    }
    private void hush() {
        if (out == null) return;
        try { for (int c = 0; c < 16; c++) out.send(new ShortMessage(176, c, 123, 0), -1); }
        catch (InvalidMidiDataException e) {}
    }
    public void stop() {
        if (!running) return;
        running = false;
        generation++;
        hush();
    }
    public void setLoopCount(int count) { loops = count; }
    public int getLoopCount() { return loops; }
    public float getTempoInBPM() { return 60000000 / tempo; }
    public void setTempoInBPM(float bpm) { if (bpm > 0) tempo = 60000000 / bpm; }
    public float getTempoFactor() { return factor; }
    public void setTempoFactor(float f) { if (f > 0) factor = f; }
    public long getTickLength() { return sequence == null ? 0 : sequence.getTickLength(); }
    public long getTickPosition() {
        if (!running) return tick;
        return Math.min(getTickLength(), tick + (long) ((System.nanoTime() - since) / 1000.0 / microsPerTick()));
    }
    public void setTickPosition(long to) {
        if (sequence == null) return;
        boolean was = running;
        stop();
        next = 0;
        while (next < events.size() && events.get(next).getTick() < to) {
            int t = Sequence.tempo(events.get(next).getMessage());
            if (t >= 0) tempo = t;
            next++;
        }
        tick = Math.max(0, Math.min(to, getTickLength()));
        if (was) start();
    }
    public long getMicrosecondLength() { return sequence == null ? 0 : sequence.getMicrosecondLength(); }
    public long getMicrosecondPosition() { return sequence == null ? 0 : (long) (getTickPosition() * microsPerTick()); }
    public void setMicrosecondPosition(long at) { if (sequence != null) setTickPosition((long) (at / microsPerTick())); }
    public boolean addMetaEventListener(MetaEventListener l) { listeners.add(l); return true; }
    public void removeMetaEventListener(MetaEventListener l) { listeners.remove(l); }
}
