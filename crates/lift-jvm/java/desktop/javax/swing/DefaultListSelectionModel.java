package javax.swing;
import javax.swing.event.*;
public class DefaultListSelectionModel implements ListSelectionModel {
    private final java.util.TreeSet<Integer> chosen = new java.util.TreeSet<>();
    private final java.util.ArrayList<ListSelectionListener> listeners = new java.util.ArrayList<>();
    private int mode = MULTIPLE_INTERVAL_SELECTION, anchor = -1, lead = -1;
    private Object source = this;
    /** Whose listeners these are: a list tells them of itself. */
    public void addListSelectionListener(ListSelectionListener l) { listeners.add(l); }
    void from(Object list) { source = list; }
    public void setSelectionMode(int m) { mode = m; }
    public int getSelectionMode() { return mode; }
    public boolean isSelectedIndex(int i) { return chosen.contains(i); }
    public boolean isSelectionEmpty() { return chosen.isEmpty(); }
    public int getMinSelectionIndex() { return chosen.isEmpty() ? -1 : chosen.first(); }
    public int getMaxSelectionIndex() { return chosen.isEmpty() ? -1 : chosen.last(); }
    public int getLeadSelectionIndex() { return lead; }
    public boolean getValueIsAdjusting() { return false; }
    int[] all() {
        int[] out = new int[chosen.size()];
        int n = 0;
        for (int i : chosen) out[n++] = i;
        return out;
    }
    private void tell(java.util.TreeSet<Integer> was, int before) {
        if (was.equals(chosen)) return;
        int lo = Integer.MAX_VALUE, hi = -1;
        for (int i : was) if (!chosen.contains(i)) { lo = Math.min(lo, i); hi = Math.max(hi, i); }
        for (int i : chosen) if (!was.contains(i)) { lo = Math.min(lo, i); hi = Math.max(hi, i); }
        /* As Swing does, where the lead moves from and to is told too. */
        if (before != lead) for (int i : new int[] {before, lead}) if (i >= 0) { lo = Math.min(lo, i); hi = Math.max(hi, i); }
        ListSelectionEvent e = new ListSelectionEvent(source, lo, hi, false);
        for (ListSelectionListener l : listeners) l.valueChanged(e);
    }
    private void add(int a, int b) { for (int i = Math.min(a, b); i <= Math.max(a, b); i++) if (i >= 0) chosen.add(i); }
    public void setSelectionInterval(int a, int b) {
        java.util.TreeSet<Integer> was = new java.util.TreeSet<>(chosen);
        int before = lead;
        chosen.clear();
        if (mode == SINGLE_SELECTION) a = b;
        anchor = a;
        lead = b;
        add(a, b);
        tell(was, before);
    }
    public void addSelectionInterval(int a, int b) {
        if (mode != MULTIPLE_INTERVAL_SELECTION) { setSelectionInterval(a, b); return; }
        java.util.TreeSet<Integer> was = new java.util.TreeSet<>(chosen);
        int before = lead;
        anchor = a;
        lead = b;
        add(a, b);
        tell(was, before);
    }
    public void removeSelectionInterval(int a, int b) {
        java.util.TreeSet<Integer> was = new java.util.TreeSet<>(chosen);
        int before = lead;
        for (int i = Math.min(a, b); i <= Math.max(a, b); i++) chosen.remove(i);
        tell(was, before);
    }
    public void clearSelection() {
        java.util.TreeSet<Integer> was = new java.util.TreeSet<>(chosen);
        int before = lead;
        chosen.clear();
        anchor = lead = -1;
        tell(was, before);
    }
    /** A click, or an arrow key, with whatever is held down. */
    void pick(int i, boolean shift, boolean command) {
        if (shift && anchor >= 0 && mode != SINGLE_SELECTION) { int a = anchor; setSelectionInterval(a, i); }
        else if (command && chosen.contains(i)) removeSelectionInterval(i, i);
        else if (command) addSelectionInterval(i, i);
        else setSelectionInterval(i, i);
    }
    /** Rows have gone or come: those past `size` are no longer chosen. */
    void trim(int size) {
        java.util.TreeSet<Integer> was = new java.util.TreeSet<>(chosen);
        int before = lead;
        for (int i : was) if (i >= size) chosen.remove(i);
        if (lead >= size) lead = size - 1;
        if (anchor >= size) anchor = -1;
        tell(was, before);
    }
}
