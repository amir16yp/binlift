package java.awt.event;
public class MouseEvent extends InputEvent {
    public static final int BUTTON1 = 1, BUTTON2 = 2, BUTTON3 = 3;
    private final int x, y, button, clicks;
    public MouseEvent(Object source, long when, int x, int y, int button, int clicks) { super(source, when); this.x = x; this.y = y; this.button = button; this.clicks = clicks; }
    public int getX() { return x; }
    public int getY() { return y; }
    public java.awt.Point getPoint() { return new java.awt.Point(x, y); }
    public int getButton() { return button; }
    public int getClickCount() { return clicks; }
}
