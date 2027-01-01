package java.awt.geom;
public class AffineTransform implements Cloneable {
    double m00 = 1, m10, m01, m11 = 1, m02, m12;
    public AffineTransform() {}
    public AffineTransform(AffineTransform o) { setTransform(o); }
    public AffineTransform(double a, double b, double c, double d, double e, double f) { m00 = a; m10 = b; m01 = c; m11 = d; m02 = e; m12 = f; }
    public static AffineTransform getTranslateInstance(double x, double y) { AffineTransform t = new AffineTransform(); t.translate(x, y); return t; }
    public static AffineTransform getScaleInstance(double x, double y) { AffineTransform t = new AffineTransform(); t.scale(x, y); return t; }
    public static AffineTransform getRotateInstance(double a) { AffineTransform t = new AffineTransform(); t.rotate(a); return t; }
    public static AffineTransform getRotateInstance(double a, double x, double y) { AffineTransform t = new AffineTransform(); t.rotate(a, x, y); return t; }
    public void setTransform(AffineTransform o) { m00 = o.m00; m10 = o.m10; m01 = o.m01; m11 = o.m11; m02 = o.m02; m12 = o.m12; }
    public void setToIdentity() { m00 = m11 = 1; m10 = m01 = m02 = m12 = 0; }
    public void preTranslate(double x, double y) { m02 += x; m12 += y; }
    public void translate(double x, double y) { m02 += m00 * x + m01 * y; m12 += m10 * x + m11 * y; }
    public void scale(double x, double y) { m00 *= x; m10 *= x; m01 *= y; m11 *= y; }
    public void shear(double x, double y) {
        double a = m00, b = m10;
        m00 += m01 * y; m10 += m11 * y; m01 += a * x; m11 += b * x;
    }
    public void rotate(double angle) {
        double c = Math.cos(angle), s = Math.sin(angle), a = m00, b = m10;
        m00 = a * c + m01 * s; m10 = b * c + m11 * s; m01 = m01 * c - a * s; m11 = m11 * c - b * s;
    }
    public void rotate(double angle, double x, double y) { translate(x, y); rotate(angle); translate(-x, -y); }
    public void concatenate(AffineTransform o) {
        double a = m00 * o.m00 + m01 * o.m10, b = m10 * o.m00 + m11 * o.m10, c = m00 * o.m01 + m01 * o.m11, d = m10 * o.m01 + m11 * o.m11;
        double e = m00 * o.m02 + m01 * o.m12 + m02, f = m10 * o.m02 + m11 * o.m12 + m12;
        m00 = a; m10 = b; m01 = c; m11 = d; m02 = e; m12 = f;
    }
    public Point2D transform(Point2D p, Point2D into) {
        if (into == null) into = new Point2D.Double();
        into.setLocation(m00 * p.getX() + m01 * p.getY() + m02, m10 * p.getX() + m11 * p.getY() + m12);
        return into;
    }
    public double getTranslateX() { return m02; }
    public double getTranslateY() { return m12; }
    public double getScaleX() { return m00; }
    public double getScaleY() { return m11; }
    public double getShearX() { return m01; }
    public double getShearY() { return m10; }
    public Object clone() { return new AffineTransform(this); }
}
