package javax.swing;
import java.awt.event.*;
public class Timer {
    private int delay;
    private long due;
    private boolean running, repeats = true;
    private final java.util.ArrayList<ActionListener> listeners = new java.util.ArrayList<>();
    public Timer(int delay, ActionListener l) { this.delay = delay; if (l != null) listeners.add(l); }
    public void addActionListener(ActionListener l) { listeners.add(l); }
    public void setRepeats(boolean r) { repeats = r; }
    public void setDelay(int d) { delay = d; }
    public boolean isRunning() { return running; }
    public void start() { running = true; due = System.currentTimeMillis() + delay; java.awt.Toolkit.schedule(this); }
    public void stop() { running = false; java.awt.Toolkit.unschedule(this); }
    public void restart() { stop(); start(); }
    public void poll(long now) {
        if (!running || now < due) return;
        due += delay;
        if (due < now) due = now + delay;
        if (!repeats) stop();
        for (ActionListener l : listeners) l.actionPerformed(new ActionEvent(this, 1001, null));
    }
    public void setCoalesce(boolean b) {}
}
