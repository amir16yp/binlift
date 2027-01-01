// Threads, the library, files and sockets: compared with what the JVM prints.
import java.util.*;
import java.util.concurrent.*;
import java.util.concurrent.atomic.*;
import java.util.concurrent.locks.*;
import java.util.function.*;
import java.util.regex.*;
import java.util.stream.*;
import java.io.*;
import java.net.*;
import java.nio.file.*;

public class Libraries {
    record Point(int x, String name) {}
    sealed interface S {} record A(int v) implements S {} record B(String s) implements S {}
    enum Op { ADD, MUL }
    static int shared;
    static synchronized void bump() { shared++; }
    static volatile boolean stop;

    static String describe(Object o) {
        return switch (o) {
            case A a when a.v() > 5 -> "big " + a.v();
            case A a -> "A " + a.v();
            case B b -> "B " + b.s();
            case String s -> "string " + s;
            default -> "other";
        };
    }

    static void threads() throws Exception {
        Thread[] ts = new Thread[8];
        for (int i = 0; i < ts.length; i++) { ts[i] = new Thread(() -> { for (int k = 0; k < 20000; k++) bump(); }); ts[i].start(); }
        for (Thread t : ts) t.join();
        System.out.println("shared " + shared);
        // A busy loop must let the others run.
        Thread spin = new Thread(() -> { long n = 0; while (!stop) n++; System.out.println("stopped"); });
        spin.start();
        Thread.sleep(30);
        stop = true;
        spin.join();
        Object lock = new Object();
        ArrayDeque<Integer> q = new ArrayDeque<>();
        Thread consumer = new Thread(() -> {
            int sum = 0;
            try {
                while (true) {
                    synchronized (lock) {
                        while (q.isEmpty()) lock.wait();
                        int v = q.poll();
                        if (v < 0) break;
                        sum += v;
                    }
                }
            } catch (InterruptedException e) { System.out.println("interrupted"); }
            System.out.println("consumed " + sum);
        });
        consumer.start();
        for (int i = 1; i <= 100; i++) { synchronized (lock) { q.add(i); lock.notify(); } }
        synchronized (lock) { q.add(-1); lock.notifyAll(); }
        consumer.join();
        Thread sleeper = new Thread(() -> { try { Thread.sleep(100000); } catch (InterruptedException e) { System.out.println(e.getMessage()); } });
        sleeper.start(); Thread.sleep(5); sleeper.interrupt(); sleeper.join();
        ExecutorService pool = Executors.newFixedThreadPool(4);
        List<Future<Integer>> fs = new ArrayList<>();
        for (int i = 0; i < 10; i++) { int n = i; fs.add(pool.submit(() -> n * n)); }
        int total = 0;
        for (Future<Integer> f : fs) total += f.get();
        pool.shutdown();
        pool.awaitTermination(5, TimeUnit.SECONDS);
        System.out.println("total " + total);
        AtomicInteger a = new AtomicInteger();
        CountDownLatch latch = new CountDownLatch(3);
        ReentrantLock rl = new ReentrantLock();
        for (int i = 0; i < 3; i++) new Thread(() -> { rl.lock(); try { a.addAndGet(5); } finally { rl.unlock(); } latch.countDown(); }).start();
        latch.await();
        System.out.println(a.get() + " " + CompletableFuture.supplyAsync(() -> "cf").thenApply(s -> s + "!").join());
        BlockingQueue<String> bq = new LinkedBlockingQueue<>(2);
        new Thread(() -> { try { for (String s : new String[] {"a", "b", "c", "d"}) bq.put(s); } catch (InterruptedException e) {} }).start();
        for (int i = 0; i < 4; i++) System.out.print(bq.take());
        System.out.println();
        Thread bad = new Thread(() -> { throw new IllegalStateException("in a thread"); }, "worker");
        bad.start(); bad.join();
    }

    static void library() throws Exception {
        System.out.println(new Point(1, "p") + " " + new Point(1, "p").equals(new Point(1, "p")) + " " + (new Point(2, "q").hashCode() == new Point(2, "q").hashCode()));
        for (Object o : new Object[] {new A(1), new A(9), new B("x"), "s", 4}) System.out.print(describe(o) + "; ");
        System.out.println();
        System.out.println(Op.valueOf("MUL") + " " + Class.forName("java.lang.String").getSimpleName() + " " + StringBuilder.class.getName());
        System.out.println(IntStream.rangeClosed(1, 10).filter(i -> i % 2 == 0).mapToObj(Integer::toString).collect(Collectors.joining(",", "<", ">")));
        System.out.println(Stream.of("pear", "apple", "fig", "apple").distinct().sorted().toList() + " " + IntStream.of(3, 1, 2).sum());
        System.out.println(Stream.of("aa", "b", "cc", "ddd").collect(Collectors.groupingBy(String::length, Collectors.counting())));
        Map<String, Integer> h = new HashMap<>();
        for (String s : "the quick brown fox jumps over the lazy dog and runs far away from here".split(" ")) h.merge(s, 1, Integer::sum);
        System.out.println(h);
        System.out.println(new TreeMap<>(h).firstKey() + " " + new TreeSet<>(List.of(5, 2, 9)) + " " + new LinkedHashMap<>(Map.of("k", 1)));
        PriorityQueue<int[]> pq = new PriorityQueue<>((x, y) -> x[0] - y[0]);
        for (int v : new int[] {5, 1, 4, 2, 3}) pq.add(new int[] {v});
        while (!pq.isEmpty()) System.out.print(pq.poll()[0]);
        System.out.println();
        List<String> l = new ArrayList<>(List.of("b", "a", "c"));
        Collections.sort(l);
        Collections.shuffle(l, new Random(7));
        System.out.println(l + " " + Arrays.toString(new int[] {1, 2}) + " " + Optional.of(3).map(x -> x * 2).orElse(0));
        l.sort(Comparator.comparing((String s) -> s).reversed());
        System.out.println(l + " " + new LinkedList<>(l).peekFirst() + " " + new Stack<String>().isEmpty());
        Matcher m = Pattern.compile("(\\w+)@(\\w+)\\.com").matcher("a bob@site.com and eve@host.com!");
        while (m.find()) System.out.print(m.group(2) + ":" + m.group(1) + " ");
        System.out.println();
        System.out.println("a1b22c333".replaceAll("\\d+", "#") + " " + Arrays.toString("x, y ,z".split("\\s*,\\s*")) + " " + "2024-01-31".matches("\\d{4}-\\d\\d-\\d\\d") + " " + "abcabc".replaceAll("(a)(b)", "$2$1") + " " + "aaa".matches("(a|b)*a"));
        System.out.println(String.format("%,d %+d %08.3f %-6s| %5.1f %X %c %b %s", 1234567, 5, -3.5, "ab", 2.25, 255, 'z', true, 1.5));
        System.out.println(String.join("/", "a", "b") + " " + "  x  ".strip() + "|" + "ü€".getBytes().length + " " + new String("héllo".getBytes()) + " " + Long.toString(-255, 16) + " " + Integer.parseInt("ff", 16) + " " + Math.addExact(1, 2));
        StringTokenizer st = new StringTokenizer("one two  three");
        System.out.println(st.countTokens() + " " + new Scanner("12 34\nrest of line").nextInt());
        try { Object[] o = new Object[1]; System.out.println(o[2]); } catch (RuntimeException e) { System.out.println(e.getClass().getSimpleName()); }
        try { new ArrayList<>(List.of(1, 2)).forEach(x -> { throw new UnsupportedOperationException("no " + x); }); } catch (UnsupportedOperationException e) { System.out.println(e.getMessage()); }
    }

    static void io() throws Exception {
        File dir = Files.createDirectories(Path.of("scratch", "in")).toFile();
        Path file = dir.toPath().resolve("a.txt");
        Files.writeString(file, "one\ntwo\n");
        try (PrintWriter w = new PrintWriter(new FileWriter(file.toFile(), true))) { w.println("three"); w.printf("%d%n", 4); }
        System.out.println(Files.readAllLines(file) + " " + file.toFile().length() + " " + Arrays.toString(dir.list()));
        try (BufferedReader r = new BufferedReader(new FileReader(file.toString()))) { System.out.println(r.readLine()); }
        File data = new File(dir, "d.bin");
        try (DataOutputStream o = new DataOutputStream(new BufferedOutputStream(new FileOutputStream(data)))) { o.writeInt(-7); o.writeDouble(2.5); o.writeUTF("hi"); o.writeLong(1L << 40); }
        try (DataInputStream i = new DataInputStream(new FileInputStream(data))) { System.out.println(i.readInt() + " " + i.readDouble() + " " + i.readUTF() + " " + i.readLong()); }
        try { new FileInputStream("missing"); } catch (FileNotFoundException e) { System.out.println("not found"); }
        Properties p = new Properties();
        p.load(new StringReaderStream("a=1\n# c\nb : two\n"));
        System.out.println(p.getProperty("a") + p.getProperty("b"));
        data.delete(); file.toFile().delete(); dir.delete(); new File("scratch").delete();
        System.out.println(new File("scratch").exists());
        ServerSocket server = new ServerSocket(47123);
        Thread echo = new Thread(() -> {
            try (Socket s = server.accept()) {
                BufferedReader r = new BufferedReader(new InputStreamReader(s.getInputStream()));
                new PrintStream(s.getOutputStream(), true).println("echo " + r.readLine());
            } catch (IOException e) { System.out.println(e); }
        });
        echo.start();
        try (Socket s = new Socket("localhost", 47123)) {
            new PrintWriter(s.getOutputStream(), true).println("over tcp");
            System.out.println(new BufferedReader(new InputStreamReader(s.getInputStream())).readLine());
        }
        echo.join();
        server.close();
    }
    static class StringReaderStream extends ByteArrayInputStream { StringReaderStream(String s) { super(s.getBytes()); } }

    public static void main(String[] args) throws Exception {
        threads();
        library();
        io();
    }
}
