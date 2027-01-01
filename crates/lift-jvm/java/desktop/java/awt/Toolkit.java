package java.awt;
import java.awt.event.*;
import java.awt.image.BufferedImage;

/** The windows of the program, and what the host tells of them. */
public class Toolkit {
    static java.util.ArrayList<Frame> frames = new java.util.ArrayList<>();
    static java.util.ArrayList<javax.swing.Timer> timers = new java.util.ArrayList<>();
    static java.util.ArrayList<Runnable> later = new java.util.ArrayList<>();
    static boolean dirty = true;
    /* The program draws the window itself, through a buffer strategy. */
    static boolean active;
    static Thread events;
    /** An open menu, drawn over everything. */
    static Component popup;
    private static Component focus, pressed;
    private static int pressX, pressY, clicks;
    private static long lastClick;

    public static Toolkit getDefaultToolkit() { return new Toolkit(); }
    public void sync() { if (active) show(); }
    public Dimension getScreenSize() { return new Dimension(1440, 900); }
    public void beep() {}
    public java.awt.datatransfer.Clipboard getSystemClipboard() { return SystemClipboard.IT; }
    public int getMenuShortcutKeyMask() { return InputEvent.META_MASK; }
    public int getMenuShortcutKeyMaskEx() { return InputEvent.META_DOWN_MASK; }
    static native void clipboardPut(String text);
    static native String clipboardGet();
    public Image getImage(String path) {
        try (java.io.InputStream in = new java.io.FileInputStream(path)) { return BufferedImage.decoded(in.readAllBytes()); }
        catch (java.io.IOException e) { return null; }
    }
    public Image getImage(java.net.URL u) {
        if (u == null) return null;
        try { return BufferedImage.decoded(u.openStream().readAllBytes()); }
        catch (java.io.IOException e) { return null; }
    }
    public Image createImage(String path) { return getImage(path); }
    public Image createImage(java.net.URL u) { return getImage(u); }

    static native void open(String title, int width, int height);
    static native void present();
    static void show() { present(); }

    public static void schedule(javax.swing.Timer t) { if (!timers.contains(t)) timers.add(t); }
    public static void unschedule(javax.swing.Timer t) { timers.remove(t); }
    public static void invokeLater(Runnable r) { later.add(r); }
    public static boolean isEventThread() { return Thread.currentThread() == events; }
    public static void invokeAndWait(Runnable r) throws InterruptedException {
        if (isEventThread()) throw new Error("Cannot call invokeAndWait from the event dispatcher thread");
        boolean[] done = new boolean[1];
        later.add(() -> { r.run(); done[0] = true; });
        while (!done[0]) Thread.sleep(1);
    }
    static void focus(Component c) {
        if (focus == c) return;
        Component old = focus;
        focus = c;
        if (old != null) for (FocusListener l : old.focusListeners) l.focusLost(new FocusEvent(old));
        if (c != null) for (FocusListener l : c.focusListeners) l.focusGained(new FocusEvent(c));
        dirty = true;
    }
    static boolean focused(Component c) { return focus == c; }

    /** Whether the program still has something to show. */
    static boolean alive() { return !frames.isEmpty() || !later.isEmpty(); }

    /** Called by the host for every picture. */
    static void tick() {
        events = Thread.currentThread();
        while (!later.isEmpty()) later.remove(0).run();
        long now = System.currentTimeMillis();
        for (int i = 0; i < timers.size(); i++) timers.get(i).poll(now);
        if (!dirty || active || frames.isEmpty()) return;
        dirty = false;
        Frame f = frames.get(frames.size() - 1);
        f.validate();
        Graphics2D g = new Graphics2D(0, 0, f.width, f.height);
        f.paintTree(g);
        if (popup != null) popup.paintTree(g.child(popup.x, popup.y, popup.width, popup.height));
        present();
    }

    private static Point within(Component c, Component f, int x, int y) {
        for (; c != f && c != null; c = c.parent) { x -= c.x; y -= c.y; }
        return new Point(x, y);
    }

    /** 1, 2, 3: button pressed, released, moved. 4, 5: key down, up. 6: closed. 7, 8: wheel up, down. */
    static void event(int type, int a, int b) {
        InputEvent.held = type >> 8;
        type &= 255;
        events = Thread.currentThread();
        if (frames.isEmpty()) return;
        Frame f = frames.get(frames.size() - 1);
        long now = System.currentTimeMillis();
        if (type == 6) {
            for (WindowListener w : f.windowListeners) w.windowClosing(new WindowEvent(f));
            if (f.closeOperation == 3) System.exit(0);
            if (f.closeOperation != 0) f.setVisible(false);
        } else if (type == 4 || type == 5) {
            Component c = focus != null ? focus : f.firstKeyListener();
            if (c == null) c = f;
            KeyEvent ev = new KeyEvent(c, now, a, (char) b);
            if (type == 4) c.keyed(a, (char) b);
            for (int i = 0; i < c.keyListeners.size(); i++) {
                KeyListener k = c.keyListeners.get(i);
                if (type == 4) {
                    k.keyPressed(ev);
                    if (b != 0xffff) k.keyTyped(new KeyEvent(c, now, 0, (char) b));
                } else k.keyReleased(ev);
            }
        } else {
            Component target = popup != null && a >= popup.x && b >= popup.y && a < popup.x + popup.width && b < popup.y + popup.height
                ? popup.at(a - popup.x, b - popup.y) : f.at(a, b);
            if (type != 1 && pressed != null) target = pressed;
            Point p = within(target, f, a, b);
            if (popup != null && (target == popup || target.parent == popup)) p = within(target, null, a, b);
            if (type == 7 || type == 8) {
                for (Component c = target; c != null; c = c.parent) if (c.wheel(type == 7 ? -1 : 1)) break;
            } else if (type == 1) {
                pressed = target;
                clicks = now - lastClick < 400 && Math.abs(a - pressX) < 4 && Math.abs(b - pressY) < 4 ? clicks + 1 : 1;
                pressX = a;
                pressY = b;
                lastClick = now;
                if (popup != null && target != popup && target.parent != popup) { popup = null; dirty = true; }
                if (target.focusable) focus(target);
                if (!target.enabled) return;
                target.grabbed(p.x, p.y, clicks);
                for (MouseListener m : target.mouseListeners) m.mousePressed(new MouseEvent(target, now, p.x, p.y, 1, clicks));
            } else if (type == 2) {
                if (!target.enabled) { pressed = null; return; }
                for (MouseListener m : target.mouseListeners) m.mouseReleased(new MouseEvent(target, now, p.x, p.y, 1, clicks));
                if (Math.abs(a - pressX) < 4 && Math.abs(b - pressY) < 4) {
                    for (MouseListener m : target.mouseListeners) m.mouseClicked(new MouseEvent(target, now, p.x, p.y, 1, clicks));
                    target.clicked();
                }
                pressed = null;
                dirty = true;
            } else {
                if (pressed != null && target.enabled) target.held(p.x, p.y);
                for (MouseMotionListener m : target.mouseMotionListeners) {
                    MouseEvent ev = new MouseEvent(target, now, p.x, p.y, pressed != null ? 1 : 0, 0);
                    if (pressed != null) m.mouseDragged(ev); else m.mouseMoved(ev);
                }
            }
        }
    }
}
