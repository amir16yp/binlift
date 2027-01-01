package java.awt;
public class Polygon implements Shape {
    public int npoints;
    public int[] xpoints, ypoints;
    public Polygon() { xpoints = new int[4]; ypoints = new int[4]; }
    public Polygon(int[] x, int[] y, int n) { xpoints = java.util.Arrays.copyOf(x, n); ypoints = java.util.Arrays.copyOf(y, n); npoints = n; }
    public void addPoint(int x, int y) {
        if (npoints == xpoints.length) {
            xpoints = java.util.Arrays.copyOf(xpoints, npoints * 2 + 4);
            ypoints = java.util.Arrays.copyOf(ypoints, npoints * 2 + 4);
        }
        xpoints[npoints] = x;
        ypoints[npoints++] = y;
    }
    public float[][] outlines() {
        float[] p = new float[npoints * 2];
        for (int i = 0; i < npoints; i++) { p[i * 2] = xpoints[i]; p[i * 2 + 1] = ypoints[i]; }
        return new float[][] {p};
    }
}
