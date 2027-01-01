package java.lang;
public final class Math {
    public static final double PI = 3.141592653589793, E = 2.718281828459045;
    public static int abs(int a) { return a < 0 ? -a : a; }
    public static long abs(long a) { return a < 0 ? -a : a; }
    public static float abs(float a) { return a <= 0 ? 0.0f - a : a; }
    public static double abs(double a) { return a <= 0 ? 0.0 - a : a; }
    public static int min(int a, int b) { return a < b ? a : b; }
    public static int max(int a, int b) { return a > b ? a : b; }
    public static long min(long a, long b) { return a < b ? a : b; }
    public static long max(long a, long b) { return a > b ? a : b; }
    public static float min(float a, float b) { return a != a || a < b ? a : b; }
    public static float max(float a, float b) { return a != a || a > b ? a : b; }
    public static double min(double a, double b) { return a != a || a < b ? a : b; }
    public static double max(double a, double b) { return a != a || a > b ? a : b; }
    public static native double sin(double a);
    public static native double cos(double a);
    public static native double tan(double a);
    public static native double atan2(double y, double x);
    public static native double atan(double a);
    public static native double sqrt(double a);
    public static native double pow(double a, double b);
    public static native double floor(double a);
    public static native double ceil(double a);
    public static native double exp(double a);
    public static native double log(double a);
    public static double asin(double a) { return atan2(a, sqrt(1 - a * a)); }
    public static double acos(double a) { return atan2(sqrt(1 - a * a), a); }
    public static double log10(double a) { return log(a) / 2.302585092994046; }
    public static double cbrt(double a) { return a < 0 ? -pow(-a, 1.0 / 3) : pow(a, 1.0 / 3); }
    public static double rint(double a) { double f = floor(a), d = a - f; return d > 0.5 || d == 0.5 && f % 2 != 0 ? f + 1 : f; }
    public static double signum(double a) { return a > 0 ? 1 : a < 0 ? -1 : a; }
    public static float signum(float a) { return a > 0 ? 1 : a < 0 ? -1 : a; }
    public static int addExact(int a, int b) { return toIntExact((long) a + b); }
    public static int subtractExact(int a, int b) { return toIntExact((long) a - b); }
    public static int multiplyExact(int a, int b) { return toIntExact((long) a * b); }
    public static long addExact(long a, long b) { long r = a + b; if (((a ^ r) & (b ^ r)) < 0) throw new ArithmeticException("long overflow"); return r; }
    public static long multiplyExact(long a, long b) { long r = a * b; if (a != 0 && (r / a != b || a == -1 && b == Long.MIN_VALUE)) throw new ArithmeticException("long overflow"); return r; }
    public static int toIntExact(long v) { if (v != (int) v) throw new ArithmeticException("integer overflow"); return (int) v; }
    public static int clamp(long v, int lo, int hi) { return (int) Math.min(Math.max(v, lo), hi); }
    public static long floorDiv(long a, long b) { long q = a / b; return (a % b != 0 && (a ^ b) < 0) ? q - 1 : q; }
    public static long floorMod(long a, long b) { return a - floorDiv(a, b) * b; }
    public static int negateExact(int a) { return toIntExact(-(long) a); }
    public static double hypot(double x, double y) { return sqrt(x * x + y * y); }
    public static double toRadians(double d) { return d * PI / 180; }
    public static double toDegrees(double r) { return r * 180 / PI; }
    public static int round(float a) { return (int) floor(a + 0.5); }
    public static long round(double a) { return (long) floor(a + 0.5); }
    public static int floorDiv(int a, int b) { int q = a / b; return (a % b != 0 && (a ^ b) < 0) ? q - 1 : q; }
    public static int floorMod(int a, int b) { return a - floorDiv(a, b) * b; }
    private static java.util.Random random;
    public static double random() { if (random == null) random = new java.util.Random(); return random.nextDouble(); }
    public static float copySign(float a, float b) { return Float.intBitsToFloat(Float.floatToIntBits(a) & 0x7fffffff | Float.floatToIntBits(b) & 0x80000000); }
}
