package java.awt;
/** The window: its size is that of what it shows, without the title bar. */
public class Frame extends Window {
    String title;
    protected int closeOperation = 1;
    public Frame() { this(""); }
    public Frame(String t) { title = t; layout = new BorderLayout(); visible = false; width = 300; height = 200; }
    public void setTitle(String t) { title = t; }
    public String getTitle() { return title; }
    public void setResizable(boolean r) {}
    public Insets getInsets() { return new Insets(0, 0, 0, 0); }
    public void setIconImage(Image i) {}
    public void toFront() {}
    public void setUndecorated(boolean u) {}
    public void setExtendedState(int s) {}
    public void setAlwaysOnTop(boolean b) {}
    public void setLocationRelativeTo(Component c) {}
    public void pack() {
        Dimension d = getPreferredSize();
        width = Math.max(d.width, 1);
        height = Math.max(d.height, 1);
        validate();
    }
    public void setVisible(boolean v) {
        if (v == visible) return;
        visible = v;
        if (v) {
            Toolkit.frames.add(this);
            validate();
            Toolkit.open(title, width, height);
        } else Toolkit.frames.remove(this);
        repaint();
    }
    public void dispose() { setVisible(false); }
}
