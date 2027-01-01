package java.awt.event;
public class KeyEvent extends InputEvent {
    private final int code;
    private final char ch;
    public KeyEvent(Object source, long when, int code, char ch) { super(source, when); this.code = code; this.ch = ch; }
    public int getKeyCode() { return code; }
    public char getKeyChar() { return ch; }
    public static final char CHAR_UNDEFINED = 0xffff;
    public static final int VK_ENTER = 10, VK_BACK_SPACE = 8, VK_TAB = 9, VK_SHIFT = 16, VK_CONTROL = 17, VK_ALT = 18, VK_ESCAPE = 27,
        VK_SPACE = 32, VK_PAGE_UP = 33, VK_PAGE_DOWN = 34, VK_END = 35, VK_HOME = 36, VK_LEFT = 37, VK_UP = 38, VK_RIGHT = 39, VK_DOWN = 40,
        VK_DELETE = 127;
    public static final int VK_A = 65;
    public static final int VK_B = 66;
    public static final int VK_C = 67;
    public static final int VK_D = 68;
    public static final int VK_E = 69;
    public static final int VK_F = 70;
    public static final int VK_G = 71;
    public static final int VK_H = 72;
    public static final int VK_I = 73;
    public static final int VK_J = 74;
    public static final int VK_K = 75;
    public static final int VK_L = 76;
    public static final int VK_M = 77;
    public static final int VK_N = 78;
    public static final int VK_O = 79;
    public static final int VK_P = 80;
    public static final int VK_Q = 81;
    public static final int VK_R = 82;
    public static final int VK_S = 83;
    public static final int VK_T = 84;
    public static final int VK_U = 85;
    public static final int VK_V = 86;
    public static final int VK_W = 87;
    public static final int VK_X = 88;
    public static final int VK_Y = 89;
    public static final int VK_Z = 90;
    public static final int VK_0 = 48;
    public static final int VK_1 = 49;
    public static final int VK_2 = 50;
    public static final int VK_3 = 51;
    public static final int VK_4 = 52;
    public static final int VK_5 = 53;
    public static final int VK_6 = 54;
    public static final int VK_7 = 55;
    public static final int VK_8 = 56;
    public static final int VK_9 = 57;
    public int getExtendedKeyCode() { return getKeyCode(); }
}
