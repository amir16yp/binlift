package java.awt;
public final class AlphaComposite implements Composite {
    public static final int CLEAR = 1, SRC = 2, SRC_OVER = 3;
    public static final AlphaComposite SrcOver = new AlphaComposite(3, 1), Src = new AlphaComposite(2, 1), Clear = new AlphaComposite(1, 1);
    final int rule;
    final float alpha;
    private AlphaComposite(int r, float a) { rule = r; alpha = a; }
    public static AlphaComposite getInstance(int rule) { return new AlphaComposite(rule, 1); }
    public static AlphaComposite getInstance(int rule, float alpha) { return new AlphaComposite(rule, alpha); }
    public float getAlpha() { return alpha; }
    public int getRule() { return rule; }
}
