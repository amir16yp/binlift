package java.util;
import java.util.function.*;
import java.util.stream.*;
public final class Arrays {
    private static void range(int from, int to, int n) { if (from < 0 || to > n || from > to) throw new ArrayIndexOutOfBoundsException(from + ".." + to); }
    @SuppressWarnings("unchecked") private static int order(Object a, Object b, Comparator<Object> c) { return c != null ? c.compare(a, b) : ((Comparable<Object>) a).compareTo(b); }
    /* A merge sort, which leaves equals in their order. */
    private static void merge(Object[] a, Object[] spare, int lo, int hi, Comparator<Object> c) {
        if (hi - lo < 2) return;
        int mid = (lo + hi) >>> 1;
        merge(a, spare, lo, mid, c);
        merge(a, spare, mid, hi, c);
        if (order(a[mid - 1], a[mid], c) <= 0) return;
        System.arraycopy(a, lo, spare, lo, mid - lo);
        int i = lo, j = mid, out = lo;
        while (i < mid && j < hi) a[out++] = order(a[j], spare[i], c) < 0 ? a[j++] : spare[i++];
        while (i < mid) a[out++] = spare[i++];
    }
    public static void sort(Object[] a) { merge(a, new Object[a.length], 0, a.length, null); }
    @SuppressWarnings("unchecked") public static <T> void sort(T[] a, Comparator<? super T> c) { merge(a, new Object[a.length], 0, a.length, (Comparator<Object>) c); }
    @SuppressWarnings("unchecked") public static <T> void sort(T[] a, int from, int to, Comparator<? super T> c) { range(from, to, a.length); merge(a, new Object[a.length], from, to, (Comparator<Object>) c); }
    @SafeVarargs public static <T> List<T> asList(T... a) {
        return new AbstractList<T>() {
            public int size() { return a.length; }
            public T get(int i) { return a[i]; }
            public T set(int i, T v) { T old = a[i]; a[i] = v; return old; }
        };
    }
    public static <T> Stream<T> stream(T[] a) { return Stream.over(asList(a).iterator()); }
    public static IntStream stream(int[] a) { return IntStream.range(0, a.length).map(i -> a[i]); }
    public static LongStream stream(long[] a) { return LongStream.of(a); }
    public static DoubleStream stream(double[] a) { return DoubleStream.of(a); }
    public static <T> T[] copyOf(T[] a, int n) { return copyOfRange(a, 0, n); }
    @SuppressWarnings("unchecked") public static <T> T[] copyOfRange(T[] a, int from, int to) {
        T[] b = (T[]) blank(a, to - from);
        System.arraycopy(a, from, b, 0, Math.min(to, a.length) - from);
        return b;
    }
    private static native Object[] blank(Object[] like, int n);
    public static String toString(Object[] a) { return a == null ? "null" : asList(a).toString(); }
    public static String deepToString(Object[] a) {
        StringBuilder b = new StringBuilder("[");
        for (int i = 0; i < a.length; i++) {
            if (i > 0) b.append(", ");
            if (a[i] instanceof Object[]) b.append(deepToString((Object[]) a[i]));
            else if (a[i] instanceof int[]) b.append(toString((int[]) a[i]));
            else b.append(a[i]);
        }
        return b.append(']').toString();
    }
    public static boolean equals(Object[] a, Object[] b) {
        if (a == b) return true;
        if (a == null || b == null || a.length != b.length) return false;
        for (int i = 0; i < a.length; i++) if (!Objects.equals(a[i], b[i])) return false;
        return true;
    }
    public static int hashCode(Object[] a) { int h = 1; for (Object o : a) h = 31 * h + Objects.hashCode(o); return h; }
    public static void fill(Object[] a, Object v) { for (int i = 0; i < a.length; i++) a[i] = v; }
    public static <T> void setAll(T[] a, IntFunction<? extends T> f) { for (int i = 0; i < a.length; i++) a[i] = f.apply(i); }
    public static void setAll(int[] a, IntUnaryOperator f) { for (int i = 0; i < a.length; i++) a[i] = f.applyAsInt(i); }
    public static void fill(boolean[] a, boolean v) { for (int i = 0; i < a.length; i++) a[i] = v; }
    public static void fill(boolean[] a, int from, int to, boolean v) { range(from, to, a.length); for (int i = from; i < to; i++) a[i] = v; }
    public static boolean[] copyOf(boolean[] a, int n) { boolean[] b = new boolean[n]; System.arraycopy(a, 0, b, 0, Math.min(n, a.length)); return b; }
    public static boolean[] copyOfRange(boolean[] a, int from, int to) { boolean[] b = new boolean[to - from]; System.arraycopy(a, from, b, 0, Math.min(to, a.length) - from); return b; }
    public static boolean equals(boolean[] a, boolean[] b) { if (a == b) return true; if (a == null || b == null || a.length != b.length) return false; for (int i = 0; i < a.length; i++) if (a[i] != b[i]) return false; return true; }
    public static String toString(boolean[] a) { if (a == null) return "null"; StringBuilder s = new StringBuilder("["); for (int i = 0; i < a.length; i++) { if (i > 0) s.append(", "); s.append(a[i]); } return s.append(']').toString(); }
    public static void fill(byte[] a, byte v) { for (int i = 0; i < a.length; i++) a[i] = v; }
    public static void fill(byte[] a, int from, int to, byte v) { range(from, to, a.length); for (int i = from; i < to; i++) a[i] = v; }
    public static byte[] copyOf(byte[] a, int n) { byte[] b = new byte[n]; System.arraycopy(a, 0, b, 0, Math.min(n, a.length)); return b; }
    public static byte[] copyOfRange(byte[] a, int from, int to) { byte[] b = new byte[to - from]; System.arraycopy(a, from, b, 0, Math.min(to, a.length) - from); return b; }
    public static boolean equals(byte[] a, byte[] b) { if (a == b) return true; if (a == null || b == null || a.length != b.length) return false; for (int i = 0; i < a.length; i++) if (a[i] != b[i]) return false; return true; }
    public static String toString(byte[] a) { if (a == null) return "null"; StringBuilder s = new StringBuilder("["); for (int i = 0; i < a.length; i++) { if (i > 0) s.append(", "); s.append(a[i]); } return s.append(']').toString(); }
    public static void fill(char[] a, char v) { for (int i = 0; i < a.length; i++) a[i] = v; }
    public static void fill(char[] a, int from, int to, char v) { range(from, to, a.length); for (int i = from; i < to; i++) a[i] = v; }
    public static char[] copyOf(char[] a, int n) { char[] b = new char[n]; System.arraycopy(a, 0, b, 0, Math.min(n, a.length)); return b; }
    public static char[] copyOfRange(char[] a, int from, int to) { char[] b = new char[to - from]; System.arraycopy(a, from, b, 0, Math.min(to, a.length) - from); return b; }
    public static boolean equals(char[] a, char[] b) { if (a == b) return true; if (a == null || b == null || a.length != b.length) return false; for (int i = 0; i < a.length; i++) if (a[i] != b[i]) return false; return true; }
    public static String toString(char[] a) { if (a == null) return "null"; StringBuilder s = new StringBuilder("["); for (int i = 0; i < a.length; i++) { if (i > 0) s.append(", "); s.append(a[i]); } return s.append(']').toString(); }
    public static void fill(short[] a, short v) { for (int i = 0; i < a.length; i++) a[i] = v; }
    public static void fill(short[] a, int from, int to, short v) { range(from, to, a.length); for (int i = from; i < to; i++) a[i] = v; }
    public static short[] copyOf(short[] a, int n) { short[] b = new short[n]; System.arraycopy(a, 0, b, 0, Math.min(n, a.length)); return b; }
    public static short[] copyOfRange(short[] a, int from, int to) { short[] b = new short[to - from]; System.arraycopy(a, from, b, 0, Math.min(to, a.length) - from); return b; }
    public static boolean equals(short[] a, short[] b) { if (a == b) return true; if (a == null || b == null || a.length != b.length) return false; for (int i = 0; i < a.length; i++) if (a[i] != b[i]) return false; return true; }
    public static String toString(short[] a) { if (a == null) return "null"; StringBuilder s = new StringBuilder("["); for (int i = 0; i < a.length; i++) { if (i > 0) s.append(", "); s.append(a[i]); } return s.append(']').toString(); }
    public static void fill(int[] a, int v) { for (int i = 0; i < a.length; i++) a[i] = v; }
    public static void fill(int[] a, int from, int to, int v) { range(from, to, a.length); for (int i = from; i < to; i++) a[i] = v; }
    public static int[] copyOf(int[] a, int n) { int[] b = new int[n]; System.arraycopy(a, 0, b, 0, Math.min(n, a.length)); return b; }
    public static int[] copyOfRange(int[] a, int from, int to) { int[] b = new int[to - from]; System.arraycopy(a, from, b, 0, Math.min(to, a.length) - from); return b; }
    public static boolean equals(int[] a, int[] b) { if (a == b) return true; if (a == null || b == null || a.length != b.length) return false; for (int i = 0; i < a.length; i++) if (a[i] != b[i]) return false; return true; }
    public static String toString(int[] a) { if (a == null) return "null"; StringBuilder s = new StringBuilder("["); for (int i = 0; i < a.length; i++) { if (i > 0) s.append(", "); s.append(a[i]); } return s.append(']').toString(); }
    public static void fill(long[] a, long v) { for (int i = 0; i < a.length; i++) a[i] = v; }
    public static void fill(long[] a, int from, int to, long v) { range(from, to, a.length); for (int i = from; i < to; i++) a[i] = v; }
    public static long[] copyOf(long[] a, int n) { long[] b = new long[n]; System.arraycopy(a, 0, b, 0, Math.min(n, a.length)); return b; }
    public static long[] copyOfRange(long[] a, int from, int to) { long[] b = new long[to - from]; System.arraycopy(a, from, b, 0, Math.min(to, a.length) - from); return b; }
    public static boolean equals(long[] a, long[] b) { if (a == b) return true; if (a == null || b == null || a.length != b.length) return false; for (int i = 0; i < a.length; i++) if (a[i] != b[i]) return false; return true; }
    public static String toString(long[] a) { if (a == null) return "null"; StringBuilder s = new StringBuilder("["); for (int i = 0; i < a.length; i++) { if (i > 0) s.append(", "); s.append(a[i]); } return s.append(']').toString(); }
    public static void fill(float[] a, float v) { for (int i = 0; i < a.length; i++) a[i] = v; }
    public static void fill(float[] a, int from, int to, float v) { range(from, to, a.length); for (int i = from; i < to; i++) a[i] = v; }
    public static float[] copyOf(float[] a, int n) { float[] b = new float[n]; System.arraycopy(a, 0, b, 0, Math.min(n, a.length)); return b; }
    public static float[] copyOfRange(float[] a, int from, int to) { float[] b = new float[to - from]; System.arraycopy(a, from, b, 0, Math.min(to, a.length) - from); return b; }
    public static boolean equals(float[] a, float[] b) { if (a == b) return true; if (a == null || b == null || a.length != b.length) return false; for (int i = 0; i < a.length; i++) if (a[i] != b[i]) return false; return true; }
    public static String toString(float[] a) { if (a == null) return "null"; StringBuilder s = new StringBuilder("["); for (int i = 0; i < a.length; i++) { if (i > 0) s.append(", "); s.append(a[i]); } return s.append(']').toString(); }
    public static void fill(double[] a, double v) { for (int i = 0; i < a.length; i++) a[i] = v; }
    public static void fill(double[] a, int from, int to, double v) { range(from, to, a.length); for (int i = from; i < to; i++) a[i] = v; }
    public static double[] copyOf(double[] a, int n) { double[] b = new double[n]; System.arraycopy(a, 0, b, 0, Math.min(n, a.length)); return b; }
    public static double[] copyOfRange(double[] a, int from, int to) { double[] b = new double[to - from]; System.arraycopy(a, from, b, 0, Math.min(to, a.length) - from); return b; }
    public static boolean equals(double[] a, double[] b) { if (a == b) return true; if (a == null || b == null || a.length != b.length) return false; for (int i = 0; i < a.length; i++) if (a[i] != b[i]) return false; return true; }
    public static String toString(double[] a) { if (a == null) return "null"; StringBuilder s = new StringBuilder("["); for (int i = 0; i < a.length; i++) { if (i > 0) s.append(", "); s.append(a[i]); } return s.append(']').toString(); }
    public static void sort(byte[] a) { sort(a, 0, a.length); }
    public static void sort(byte[] a, int from, int to) {
        range(from, to, a.length);
        for (int gap = (to - from) / 2; gap > 0; gap = gap == 2 ? 1 : gap * 5 / 11)
            for (int i = from + gap; i < to; i++) {
                byte v = a[i];
                int j = i;
                for (; j >= from + gap && a[j - gap] > v; j -= gap) a[j] = a[j - gap];
                a[j] = v;
            }
    }
    public static int binarySearch(byte[] a, byte v) {
        int lo = 0, hi = a.length - 1;
        while (lo <= hi) { int mid = (lo + hi) >>> 1; if (a[mid] < v) lo = mid + 1; else if (a[mid] > v) hi = mid - 1; else return mid; }
        return -lo - 1;
    }
    public static int hashCode(byte[] a) { int h = 1; for (byte v : a) h = 31 * h + (int) v; return h; }
    public static void sort(char[] a) { sort(a, 0, a.length); }
    public static void sort(char[] a, int from, int to) {
        range(from, to, a.length);
        for (int gap = (to - from) / 2; gap > 0; gap = gap == 2 ? 1 : gap * 5 / 11)
            for (int i = from + gap; i < to; i++) {
                char v = a[i];
                int j = i;
                for (; j >= from + gap && a[j - gap] > v; j -= gap) a[j] = a[j - gap];
                a[j] = v;
            }
    }
    public static int binarySearch(char[] a, char v) {
        int lo = 0, hi = a.length - 1;
        while (lo <= hi) { int mid = (lo + hi) >>> 1; if (a[mid] < v) lo = mid + 1; else if (a[mid] > v) hi = mid - 1; else return mid; }
        return -lo - 1;
    }
    public static int hashCode(char[] a) { int h = 1; for (char v : a) h = 31 * h + (int) v; return h; }
    public static void sort(short[] a) { sort(a, 0, a.length); }
    public static void sort(short[] a, int from, int to) {
        range(from, to, a.length);
        for (int gap = (to - from) / 2; gap > 0; gap = gap == 2 ? 1 : gap * 5 / 11)
            for (int i = from + gap; i < to; i++) {
                short v = a[i];
                int j = i;
                for (; j >= from + gap && a[j - gap] > v; j -= gap) a[j] = a[j - gap];
                a[j] = v;
            }
    }
    public static int binarySearch(short[] a, short v) {
        int lo = 0, hi = a.length - 1;
        while (lo <= hi) { int mid = (lo + hi) >>> 1; if (a[mid] < v) lo = mid + 1; else if (a[mid] > v) hi = mid - 1; else return mid; }
        return -lo - 1;
    }
    public static int hashCode(short[] a) { int h = 1; for (short v : a) h = 31 * h + (int) v; return h; }
    public static void sort(int[] a) { sort(a, 0, a.length); }
    public static void sort(int[] a, int from, int to) {
        range(from, to, a.length);
        for (int gap = (to - from) / 2; gap > 0; gap = gap == 2 ? 1 : gap * 5 / 11)
            for (int i = from + gap; i < to; i++) {
                int v = a[i];
                int j = i;
                for (; j >= from + gap && a[j - gap] > v; j -= gap) a[j] = a[j - gap];
                a[j] = v;
            }
    }
    public static int binarySearch(int[] a, int v) {
        int lo = 0, hi = a.length - 1;
        while (lo <= hi) { int mid = (lo + hi) >>> 1; if (a[mid] < v) lo = mid + 1; else if (a[mid] > v) hi = mid - 1; else return mid; }
        return -lo - 1;
    }
    public static int hashCode(int[] a) { int h = 1; for (int v : a) h = 31 * h + (int) v; return h; }
    public static void sort(long[] a) { sort(a, 0, a.length); }
    public static void sort(long[] a, int from, int to) {
        range(from, to, a.length);
        for (int gap = (to - from) / 2; gap > 0; gap = gap == 2 ? 1 : gap * 5 / 11)
            for (int i = from + gap; i < to; i++) {
                long v = a[i];
                int j = i;
                for (; j >= from + gap && a[j - gap] > v; j -= gap) a[j] = a[j - gap];
                a[j] = v;
            }
    }
    public static int binarySearch(long[] a, long v) {
        int lo = 0, hi = a.length - 1;
        while (lo <= hi) { int mid = (lo + hi) >>> 1; if (a[mid] < v) lo = mid + 1; else if (a[mid] > v) hi = mid - 1; else return mid; }
        return -lo - 1;
    }
    public static int hashCode(long[] a) { int h = 1; for (long v : a) h = 31 * h + (int) v; return h; }
    public static void sort(float[] a) { sort(a, 0, a.length); }
    public static void sort(float[] a, int from, int to) {
        range(from, to, a.length);
        for (int gap = (to - from) / 2; gap > 0; gap = gap == 2 ? 1 : gap * 5 / 11)
            for (int i = from + gap; i < to; i++) {
                float v = a[i];
                int j = i;
                for (; j >= from + gap && a[j - gap] > v; j -= gap) a[j] = a[j - gap];
                a[j] = v;
            }
    }
    public static int binarySearch(float[] a, float v) {
        int lo = 0, hi = a.length - 1;
        while (lo <= hi) { int mid = (lo + hi) >>> 1; if (a[mid] < v) lo = mid + 1; else if (a[mid] > v) hi = mid - 1; else return mid; }
        return -lo - 1;
    }
    public static int hashCode(float[] a) { int h = 1; for (float v : a) h = 31 * h + (int) v; return h; }
    public static void sort(double[] a) { sort(a, 0, a.length); }
    public static void sort(double[] a, int from, int to) {
        range(from, to, a.length);
        for (int gap = (to - from) / 2; gap > 0; gap = gap == 2 ? 1 : gap * 5 / 11)
            for (int i = from + gap; i < to; i++) {
                double v = a[i];
                int j = i;
                for (; j >= from + gap && a[j - gap] > v; j -= gap) a[j] = a[j - gap];
                a[j] = v;
            }
    }
    public static int binarySearch(double[] a, double v) {
        int lo = 0, hi = a.length - 1;
        while (lo <= hi) { int mid = (lo + hi) >>> 1; if (a[mid] < v) lo = mid + 1; else if (a[mid] > v) hi = mid - 1; else return mid; }
        return -lo - 1;
    }
    public static int hashCode(double[] a) { int h = 1; for (double v : a) h = 31 * h + (int) v; return h; }
}
