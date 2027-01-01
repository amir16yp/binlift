package java.awt;
import java.awt.geom.AffineTransform;
import java.awt.image.BufferedImage;
public class Graphics2D extends Graphics {
    Graphics2D(int x, int y, int w, int h) { super(x, y, w, h); }
    protected Graphics2D(BufferedImage into) { super(into); }
    public Graphics create() {
        Graphics2D g = target == null ? new Graphics2D(0, 0, cw, ch) : new Graphics2D(target);
        g.copy(this);
        return g;
    }
    public void setStroke(Stroke s) { if (s instanceof BasicStroke) stroke = ((BasicStroke) s).width; }
    public Stroke getStroke() { return new BasicStroke(stroke); }
    public void setRenderingHint(RenderingHints.Key k, Object v) {}
    public void addRenderingHints(java.util.Map<?, ?> m) {}
    public void drawString(String s, float x, float y) { string(s, x, y); }
    public void setPaint(Paint p) {
        if (p instanceof Color) setColor((Color) p);
        else if (p instanceof GradientPaint) { gradient = (GradientPaint) p; argb = gradient.from.argb; }
    }
    public Paint getPaint() { return gradient != null ? gradient : color; }
    public void setComposite(Composite c) { composite = c instanceof AlphaComposite ? (AlphaComposite) c : AlphaComposite.SrcOver; }
    public Composite getComposite() { return composite; }
    public void setBackground(Color c) { cleared = c; }
    public Color getBackground() { return cleared; }
    public void rotate(double a) { at.rotate(a); }
    public void rotate(double a, double x, double y) { at.rotate(a, x, y); }
    public void scale(double x, double y) { at.scale(x, y); }
    public void shear(double x, double y) { at.shear(x, y); }
    public void translate(double x, double y) { at.translate(x, y); }
    public void transform(AffineTransform t) { at.concatenate(t); }
    public AffineTransform getTransform() {
        AffineTransform t = new AffineTransform(at);
        t.preTranslate(-ox, -oy);
        return t;
    }
    public void setTransform(AffineTransform t) {
        at.setTransform(AffineTransform.getTranslateInstance(ox, oy));
        at.concatenate(t);
    }
    public void fill(Shape s) {
        float[][] o = s.outlines();
        for (float[] p : o) polygon(p);
    }
    public void draw(Shape s) {
        for (float[] p : s.outlines()) {
            for (int i = 2; i < p.length; i += 2) segment(p[i - 2], p[i - 1], p[i], p[i + 1]);
            if (s.closed() && p.length > 4) segment(p[p.length - 2], p[p.length - 1], p[0], p[1]);
        }
    }
    public boolean drawImage(Image img, AffineTransform t, java.awt.image.ImageObserver o) {
        if (img == null) return true;
        BufferedImage b = img.pixels();
        AffineTransform keep = new AffineTransform(at);
        if (t != null) at.concatenate(t);
        image(b, 0, 0, b.getWidth(), b.getHeight(), 0, 0, b.getWidth(), b.getHeight());
        at.setTransform(keep);
        return true;
    }
}
