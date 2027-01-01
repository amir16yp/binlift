package java.awt;
import java.awt.event.*;
public class Component {
    int x, y, width, height;
    Container parent;
    boolean visible = true, focusable;
    Color background, foreground;
    Font font;
    Dimension preferred;
    java.util.ArrayList<KeyListener> keyListeners = new java.util.ArrayList<>();
    java.util.ArrayList<MouseListener> mouseListeners = new java.util.ArrayList<>();
    java.util.ArrayList<MouseMotionListener> mouseMotionListeners = new java.util.ArrayList<>();

    java.util.ArrayList<java.awt.event.FocusListener> focusListeners = new java.util.ArrayList<>();
    boolean enabled = true;
    private Cursor cursor;
    private String name;
    private java.awt.image.BufferStrategy strategy;

    /* What widgets do with the keys, the button held down, and the wheel. */
    protected void keyed(int code, char c) {}
    protected void held(int x, int y) {}
    protected boolean wheel(int turns) { return false; }
    /** The button has gone down here, for the time given in a row. */
    protected void grabbed(int x, int y, int clicks) { held(x, y); }
    private static boolean quiet;
    /** While renderers are set up to be stamped, changing them asks for no new picture. */
    public static boolean quiet(boolean q) { boolean was = quiet; quiet = q; return was; }
    /** Paint this, which is in no container, into a part of another's picture. */
    public void stampAt(Graphics g, int atX, int atY, int w, int h) {
        x = atX; y = atY; width = w; height = h;
        doLayout();
        Graphics c = g.create(atX, atY, w, h);
        paintTree((Graphics2D) c);
        c.dispose();
    }

    public void addFocusListener(java.awt.event.FocusListener l) { focusListeners.add(l); }
    public void removeKeyListener(KeyListener l) { keyListeners.remove(l); }
    public void removeMouseListener(MouseListener l) { mouseListeners.remove(l); }
    public void removeMouseMotionListener(MouseMotionListener l) { mouseMotionListeners.remove(l); }
    public void setEnabled(boolean e) { enabled = e; repaint(); }
    public boolean isEnabled() { return enabled; }
    public boolean hasFocus() { return Toolkit.focused(this); }
    public boolean isFocusOwner() { return hasFocus(); }
    public void setCursor(Cursor c) { cursor = c; }
    public Cursor getCursor() { return cursor; }
    public void setName(String n) { name = n; }
    public String getName() { return name; }
    public Container getParent() { return parent; }
    public Point getLocation() { return new Point(x, y); }
    public Rectangle getBounds() { return new Rectangle(x, y, width, height); }
    public void setBounds(Rectangle r) { setBounds(r.x, r.y, r.width, r.height); }
    public void setMinimumSize(Dimension d) {}
    public void setMaximumSize(Dimension d) {}
    public Dimension getMinimumSize() { return getPreferredSize(); }
    public Dimension getMaximumSize() { return new Dimension(32767, 32767); }
    public boolean contains(int px, int py) { return px >= 0 && py >= 0 && px < width && py < height; }
    public Toolkit getToolkit() { return new Toolkit(); }
    public boolean isDisplayable() { return true; }
    public void setIgnoreRepaint(boolean b) {}
    public void invalidate() {}
    public void doLayout() { validate(); }
    public Image createImage(int w, int h) { return new java.awt.image.BufferedImage(w, h, java.awt.image.BufferedImage.TYPE_INT_RGB); }
    public void createBufferStrategy(int buffers) { strategy = new Strategy(this); }
    public java.awt.image.BufferStrategy getBufferStrategy() { return strategy; }
    Graphics2D screen() {
        int ax = 0, ay = 0;
        for (Component c = this; c.parent != null; c = c.parent) { ax += c.x; ay += c.y; }
        Graphics2D g = new Graphics2D(ax, ay, width, height);
        g.setColor(getForeground());
        g.cleared = getBackground();
        if (font != null) g.setFont(font);
        return g;
    }
    /** To draw on outside paint: what is drawn shows when disposed of. */
    public Graphics getGraphics() {
        Graphics g = screen();
        g.immediate = true;
        return g;
    }
    public void paintImmediately(int px, int py, int w, int h) { repaint(); }
    public void repaint(int px, int py, int w, int h) { repaint(); }
    public void repaint(long after) { repaint(); }
    public void paintAll(Graphics g) { paint(g); }
    public void print(Graphics g) { paint(g); }

    public int getWidth() { return width; }
    public int getHeight() { return height; }
    public int getX() { return x; }
    public int getY() { return y; }
    public Dimension getSize() { return new Dimension(width, height); }
    public void setSize(int w, int h) {
        boolean changed = w != width || h != height;
        width = w;
        height = h;
        repaint();
        if (changed && componentListeners != null) {
            java.awt.event.ComponentEvent e = new java.awt.event.ComponentEvent(this, java.awt.event.ComponentEvent.COMPONENT_RESIZED);
            for (java.awt.event.ComponentListener l : componentListeners) l.componentResized(e);
        }
    }
    private java.util.ArrayList<java.awt.event.ComponentListener> componentListeners;
    public void addComponentListener(java.awt.event.ComponentListener l) {
        if (componentListeners == null) componentListeners = new java.util.ArrayList<>();
        componentListeners.add(l);
    }
    public void setSize(Dimension d) { setSize(d.width, d.height); }
    public void setLocation(int x, int y) { this.x = x; this.y = y; repaint(); }
    public void setBounds(int x, int y, int w, int h) { setLocation(x, y); setSize(w, h); }
    public void setPreferredSize(Dimension d) { preferred = d; }
    public Dimension getPreferredSize() { return preferred != null ? new Dimension(preferred) : new Dimension(width, height); }
    public void setBackground(Color c) { background = c; repaint(); }
    public Color getBackground() { return background != null ? background : parent != null ? parent.getBackground() : new Color(238, 238, 238); }
    public void setForeground(Color c) { foreground = c; repaint(); }
    public Color getForeground() { return foreground != null ? foreground : Color.black; }
    public void setFont(Font f) { font = f; repaint(); }
    public Font getFont() { return font; }
    public FontMetrics getFontMetrics(Font f) { return new FontMetrics(f); }
    public void setVisible(boolean v) { visible = v; repaint(); }
    public boolean isVisible() { return visible; }
    public void setFocusable(boolean f) { focusable = f; }
    public void requestFocus() { Toolkit.focus(this); }
    public void setFocusable(boolean f, boolean unused) { focusable = f; }
    public boolean requestFocusInWindow() { requestFocus(); return true; }
    public void repaint() { if (!quiet) Toolkit.dirty = true; }
    public void revalidate() { repaint(); }
    public void paint(Graphics g) {}
    public void update(Graphics g) { paint(g); }
    public void addKeyListener(KeyListener l) { keyListeners.add(l); }
    public void addMouseListener(MouseListener l) { mouseListeners.add(l); }
    public void addMouseMotionListener(MouseMotionListener l) { mouseMotionListeners.add(l); }
    protected void clicked() {}
    void validate() {}

    /** Paint this and what is in it, each clipped to itself. */
    void paintTree(Graphics2D g) {
        g.setColor(getBackground());
        g.cleared = getBackground();
        if (filled()) g.fillRect(0, 0, width, height);
        g.setColor(getForeground());
        if (font != null) g.setFont(font);
        paint(g);
    }
    protected boolean filled() { return true; }
    protected boolean isPreferredSizeSet() { return preferred != null; }
    Component at(int px, int py) { return this; }
    Component firstKeyListener() { return keyListeners.isEmpty() ? null : this; }
}
