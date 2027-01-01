package javax.sound.midi;
/** Events in the order of their ticks, with the end of the track always last. */
public class Track {
    private final java.util.ArrayList<MidiEvent> events = new java.util.ArrayList<>();
    Track() {
        try { events.add(new MidiEvent(new MetaMessage(47, new byte[0], 0), 0)); }
        catch (InvalidMidiDataException e) {}
    }
    private static boolean end(MidiMessage m) { return m instanceof MetaMessage && ((MetaMessage) m).getType() == 47; }
    public boolean add(MidiEvent e) {
        MidiEvent last = events.get(events.size() - 1);
        if (end(e.getMessage())) {
            if (e.getTick() > last.getTick()) last.setTick(e.getTick());
            return true;
        }
        if (events.contains(e)) return false;
        if (e.getTick() > last.getTick()) last.setTick(e.getTick());
        int at = events.size() - 1;
        while (at > 0 && events.get(at - 1).getTick() > e.getTick()) at--;
        events.add(at, e);
        return true;
    }
    public boolean remove(MidiEvent e) { return !end(e.getMessage()) && events.remove(e); }
    public MidiEvent get(int i) { return events.get(i); }
    public int size() { return events.size(); }
    public long ticks() { return events.get(events.size() - 1).getTick(); }
}
