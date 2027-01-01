package javax.sound.midi;
public class Sequence {
    public static final float PPQ = 0.0f, SMPTE_24 = 24.0f, SMPTE_25 = 25.0f, SMPTE_30DROP = 29.97f, SMPTE_30 = 30.0f;
    protected float divisionType;
    protected int resolution;
    private final java.util.ArrayList<Track> tracks = new java.util.ArrayList<>();
    public Sequence(float divisionType, int resolution) throws InvalidMidiDataException { this(divisionType, resolution, 0); }
    public Sequence(float divisionType, int resolution, int n) throws InvalidMidiDataException {
        this.divisionType = divisionType;
        this.resolution = resolution;
        for (int i = 0; i < n; i++) createTrack();
    }
    public Track createTrack() { Track t = new Track(); tracks.add(t); return t; }
    public boolean deleteTrack(Track t) { return tracks.remove(t); }
    public Track[] getTracks() { return tracks.toArray(new Track[0]); }
    public float getDivisionType() { return divisionType; }
    public int getResolution() { return resolution; }
    public long getTickLength() {
        long n = 0;
        for (Track t : tracks) n = Math.max(n, t.ticks());
        return n;
    }
    /* Every event of every track, in order; those of one tick stay in track order. */
    java.util.ArrayList<MidiEvent> merged() {
        java.util.ArrayList<MidiEvent> all = new java.util.ArrayList<>();
        for (Track t : tracks) for (int i = 0; i < t.size(); i++) all.add(t.get(i));
        java.util.Collections.sort(all, (a, b) -> Long.compare(a.getTick(), b.getTick()));
        return all;
    }
    static int tempo(MidiMessage m) {
        if (!(m instanceof MetaMessage) || ((MetaMessage) m).getType() != 81) return -1;
        byte[] d = ((MetaMessage) m).getData();
        return (d[0] & 255) << 16 | (d[1] & 255) << 8 | d[2] & 255;
    }
    public long getMicrosecondLength() {
        long end = getTickLength();
        if (divisionType != PPQ) return (long) (end * 1000000.0 / (divisionType * resolution));
        double micros = 0;
        long tick = 0;
        int tempo = 500000;
        for (MidiEvent e : merged()) {
            int t = tempo(e.getMessage());
            if (t < 0) continue;
            micros += (e.getTick() - tick) * (double) tempo / resolution;
            tick = e.getTick();
            tempo = t;
        }
        return (long) (micros + (end - tick) * (double) tempo / resolution);
    }
}
