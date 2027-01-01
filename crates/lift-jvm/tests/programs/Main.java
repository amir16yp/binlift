// What this prints when lifted is compared with what the JVM prints.
import java.util.*;
import java.util.function.*;

public class Main {
    interface Shape { double area(); default String describe() { return "shape " + area(); } }
    static class Square implements Shape { final double s; Square(double s) { this.s = s; } public double area() { return s * s; } }
    record Pair(int a, String b) {}
    static abstract class Animal { abstract String noise(); public String toString() { return "says " + noise(); } }
    static class Dog extends Animal { String noise() { return "woof"; } }
    enum Colour { RED, GREEN, BLUE }
    static int counter;
    static final String GREETING = "hello";

    static int fib(int n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }

    public static void main(String[] args) {
        System.out.println(GREETING + " world " + 42 + ' ' + 'c' + " " + 3.5 + " " + 100L + " " + true + null);
        System.out.println(fib(30));
        Shape sq = new Square(3);
        System.out.println(sq.describe());
        System.out.println(new Dog());
        Pair p = new Pair(1, "x");
        System.out.println(p.a() + p.b());
        for (Colour c : Colour.values()) System.out.print(c + ":" + c.ordinal() + " ");
        System.out.println();
        Colour g = Colour.GREEN;
        switch (g) { case RED -> System.out.println("r"); case GREEN -> System.out.println("g"); default -> System.out.println("b"); }
        switch ("two") { case "one": System.out.println(1); break; case "two": System.out.println(2); break; }
        List<Integer> list = new ArrayList<>();
        for (int i = 0; i < 20; i++) list.add(i * i % 13);
        System.out.println(list);
        int sum = 0;
        for (int v : list) sum += v;
        System.out.println("sum=" + sum);
        Map<String, Integer> m = new HashMap<>();
        for (String w : "a b c a b a".split(" ")) m.put(w, m.getOrDefault(w, 0) + 1);
        System.out.println(m.get("a") + "," + m.get("b") + "," + m.get("c"));
        IntBinaryOperator add = (a, b) -> a + b + counter;
        counter = 5;
        System.out.println(add.applyAsInt(2, 3));
        Function<String, Integer> len = String::length;
        Supplier<ArrayList<String>> make = ArrayList::new;
        BiFunction<Integer, Integer, Integer> max = Math::max;
        int base = 7;
        Function<Integer, String> f = x -> "v" + (x + base);
        System.out.println(len.apply("abcd") + " " + make.get().size() + " " + max.apply(3, 9) + " " + f.apply(1));
        try { Object o = null; o.hashCode(); } catch (NullPointerException e) { System.out.println("npe"); }
        try { int[] a = new int[3]; a[3] = 1; } catch (ArrayIndexOutOfBoundsException e) { System.out.println(e.getMessage()); }
        try { System.out.println(1 / (counter - 5)); } catch (ArithmeticException e) { System.out.println(e); }
        finally { System.out.println("finally"); }
        try { thrower(); } catch (IllegalStateException e) { System.out.println("caught " + e.getMessage()); }
        try { Object o = "s"; Dog d = (Dog) o; } catch (ClassCastException e) { System.out.println("cce"); }
        long h = 1125899906842597L;
        for (int i = 0; i < 100000; i++) h = 31 * h + (i ^ (i >>> 3));
        System.out.println(h + " " + Long.MIN_VALUE + " " + Integer.MIN_VALUE / -1 + " " + (int) 1e20 + " " + (char) 65 + (byte) 200);
        System.out.println(1.0 / 3 + " " + 1e10 + " " + 1.5f + " " + 100.0 + " " + 1e-5 + " " + Math.sqrt(2) + " " + 0.1f + " " + (5.5 % 2));
        System.out.println(String.format("%05d|%-4s|%.3f|%x", 42, "ab", Math.PI, 255));
        int[][] grid = new int[4][5];
        grid[3][4] = 9;
        System.out.println(grid.length + " " + grid[3].length + " " + grid[3][4] + " " + (grid instanceof Object));
        // Enough garbage to collect many times.
        String keep = "";
        Object[] held = new Object[1000];
        for (int i = 0; i < 400000; i++) { held[i % 1000] = new int[100]; if (i % 40000 == 0) keep += "k" + i + ";"; }
        System.out.println(keep);
        System.out.println(new Random(42).nextInt(1000) + " " + new StringBuilder("abc").reverse());
    }
    static void thrower() { try { deep(3); } finally { System.out.println("unwinding"); } }
    static void deep(int n) { if (n == 0) throw new IllegalStateException("deep"); deep(n - 1); }
}
