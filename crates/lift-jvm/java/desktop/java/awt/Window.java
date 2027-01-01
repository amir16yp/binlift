package java.awt;
import java.awt.event.WindowListener;
public class Window extends Container {
    java.util.ArrayList<WindowListener> windowListeners = new java.util.ArrayList<>();
    public void addWindowListener(WindowListener l) { windowListeners.add(l); }
}
