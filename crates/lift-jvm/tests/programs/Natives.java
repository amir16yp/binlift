// Methods written in C (Natives.c): compared with what the JVM prints.
import java.util.*;

public class Natives {
    private int counter = 5;
    private static String greeting = "hello";

    static native int add(int a, int b);
    static native long mix(byte a, short b, char c, long d, float e, double f, boolean g);
    static native boolean odd(int x);
    static native char next(char c);
    native String shout(String s);
    native void bump(int by);
    static native int sum(int[] values);
    static native double[] squares(int n);
    static native String[] words(String text);
    static native String callBack(Natives self);
    static native Object make(int x, String y);
    static native void raise(String message);
    static native int churn(int rounds);
    static native int registered(int x);
    static native String jdk(String word);

    public static class Pair {
        final int x;
        final String y;
        public Pair(int x, String y) { this.x = x; this.y = y; }
        public String toString() { return x + "/" + y; }
    }

    String describe(int n) { return "counter " + counter + " and " + n; }
    static int triple(int n) { return 3 * n; }
    static String build(int i) { return "item " + i + new int[1000].length; }

    public static void main(String[] args) {
        System.loadLibrary("natives");
        System.out.println(add(2, 40) + " " + mix((byte) -2, (short) -300, 'A', 1L << 40, 2.5f, 3.25, true) + " " + odd(3) + " " + next('a'));
        Natives n = new Natives();
        System.out.println(n.shout("quiet words ünï"));
        n.bump(10);
        System.out.println(n.counter);
        System.out.println(sum(new int[] {1, 2, 3, 4}) + " " + Arrays.toString(squares(5)) + " " + Arrays.toString(words("a bc def")));
        System.out.println(callBack(n) + " " + greeting);
        System.out.println(make(7, "seven"));
        try { raise("from C"); }
        catch (IllegalArgumentException e) { System.out.println("caught " + e.getMessage()); }
        System.out.println(churn(20000));
        System.out.println(registered(6));
        System.out.println(jdk("wording"));
    }
}
