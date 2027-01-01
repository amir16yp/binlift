// Reflection: compared with what the JVM prints.
import java.lang.reflect.*;
import java.time.*;
import java.time.format.*;
import java.time.temporal.ChronoUnit;
import java.lang.annotation.*;
import java.util.function.Function;
import javax.sound.midi.*;
import javax.swing.*;
import javax.swing.table.*;
import javax.swing.tree.*;
import java.util.*;

public class Extras {
    enum Colour { RED, GREEN }
    @Retention(RetentionPolicy.RUNTIME) @Inherited @interface Tag {
        String value() default "none";
        int[] numbers() default {1, 2};
        Colour colour() default Colour.RED;
        Class<?> kind() default Object.class;
        long big() default 5L;
    }
    @Retention(RetentionPolicy.RUNTIME) @interface Name { String value(); }
    @Retention(RetentionPolicy.RUNTIME) @interface Nested { Name[] value(); char c(); double d(); boolean b(); String[] s() default {}; }

    @Tag("top") static class Marked<T extends Number> extends ArrayList<String> implements Comparable<Marked<T>> {
        @Tag(numbers = {3}, colour = Colour.GREEN, kind = String.class) public List<Map<String, T[]>> items;
        @Name("f") @Deprecated public int plain;
        @Nested(value = {@Name("a"), @Name("b,;% c")}, c = 'x', d = 2.5, b = true) public <U> U pick(@Name("p") List<? extends U> from, int n, List<? super Integer> sink) { return from.get(n); }
        public int compareTo(Marked<T> o) { return 0; }
    }
    static class Child extends Marked<Integer> {}

    public interface Shape { double area(); String name(int n, String... more); default String hello() { return "hi"; } }

    static void annotations() throws Exception {
        System.out.println(Marked.class.getField("plain").getAnnotation(Name.class));
        System.out.println(Child.class.getAnnotation(Tag.class).value() + " " + Child.class.getDeclaredAnnotations().length + " " + Child.class.isAnnotationPresent(Name.class));
        java.lang.reflect.Field items = Marked.class.getField("items");
        Tag tag = items.getAnnotation(Tag.class);
        System.out.println(tag.value() + " " + Arrays.toString(tag.numbers()) + " " + tag.colour() + " " + tag.kind().getSimpleName() + " " + tag.big() + " " + tag.annotationType().getSimpleName());
        System.out.println(tag.equals(Marked.class.getAnnotation(Tag.class)) + " " + tag.equals(items.getAnnotation(Tag.class)) + " " + (tag.hashCode() == items.getAnnotation(Tag.class).hashCode()));
        System.out.println(Marked.class.getField("plain").getAnnotations().length + " " + Marked.class.getField("plain").getAnnotation(Deprecated.class).forRemoval());
        Method pick = Marked.class.getMethod("pick", List.class, int.class, List.class);
        Nested n = pick.getAnnotation(Nested.class);
        System.out.println(n.value()[1].value() + " " + n.c() + " " + n.d() + " " + n.b() + " " + n.s().length);
        System.out.println(((Name) pick.getParameterAnnotations()[0][0]).value() + " " + pick.getParameterAnnotations()[1].length);

        System.out.println(items.getGenericType().getTypeName());
        System.out.println(pick.getGenericReturnType() + " " + Arrays.toString(pick.getGenericParameterTypes()));
        System.out.println(Arrays.toString(pick.getTypeParameters()) + " " + Marked.class.getTypeParameters()[0].getBounds()[0].getTypeName());
        ParameterizedType up = (ParameterizedType) Marked.class.getGenericSuperclass();
        System.out.println(up.getRawType() == ArrayList.class);
        System.out.println(up.getActualTypeArguments()[0] == String.class);
        System.out.println(Marked.class.getGenericInterfaces()[0].getTypeName());
        System.out.println(((ParameterizedType) Child.class.getGenericSuperclass()).getActualTypeArguments()[0].getTypeName());
    }

    static void proxies() throws Exception {
        InvocationHandler log = (proxy, method, args) -> {
            System.out.println("called " + method.getName() + " " + (args == null ? 0 : args.length) + " of " + method.getDeclaringClass().getSimpleName());
            if (method.getName().equals("area")) return 2.5;
            if (method.getName().equals("toString")) return "a shape";
            if (method.getName().equals("hashCode")) return 7;
            if (method.getName().equals("run")) return null;
            return "n" + args[0] + Arrays.toString((String[]) args[1]);
        };
        Shape s = (Shape) Proxy.newProxyInstance(Extras.class.getClassLoader(), new Class<?>[] {Shape.class, Runnable.class}, log);
        System.out.println(s.area() + " " + s.name(3, "a", "b") + " " + s + " " + s.hashCode());
        ((Runnable) s).run();
        System.out.println(Proxy.isProxyClass(s.getClass()) + " " + (Proxy.getInvocationHandler(s) == log) + " " + (s instanceof Runnable));
        System.out.println(s.getClass().getMethod("area").invoke(s));

        List<String> real = new ArrayList<>(List.of("x", "y"));
        @SuppressWarnings("unchecked") List<String> seen = (List<String>) Proxy.newProxyInstance(null, new Class<?>[] {List.class}, (p, m, a) -> {
            System.out.println("list." + m.getName());
            return m.invoke(real, a);
        });
        seen.add("z");
        System.out.println(seen.size() + " " + seen.get(2));
    }

    static void library() throws Exception {
        Class<?> c = Class.forName("java.util.ArrayList");
        Object list = c.getConstructor().newInstance();
        c.getMethod("add", Object.class).invoke(list, "one");
        System.out.println(list + " " + c.getMethod("size").invoke(list) + " " + c.getSuperclass().getSimpleName());
        System.out.println(String.class.getMethod("substring", int.class, int.class).invoke("reflect", 2, 5));
        System.out.println(Math.class.getMethod("max", int.class, int.class).invoke(null, 3, 9) + " " + Integer.class.getField("MAX_VALUE").get(null));
        System.out.println(Integer.class.getMethod("parseInt", String.class).invoke(null, "41"));
        Object o = new StringBuilder("ab");
        System.out.println(o.getClass().getMethod("reverse").invoke(o));
    }
    public static class Base { public int shared = 3; public String hello() { return "base"; } }
    public static class Bean extends Base {
        private int count = 7;
        public String name = "bean";
        public static double rate = 1.5;
        public Bean() {}
        public Bean(String n, int c) { name = n; count = c; }
        public int getCount() { return count; }
        public void setCount(int c) { count = c; }
        private String secret(String a, long b, char c) { return a + b + c; }
        public static int twice(int x) { return x * 2; }
        public void fail() { throw new IllegalStateException("inside"); }
    }

    static void reflect() throws Exception {
        Class<?> c = Class.forName("Extras$Bean");
        System.out.println(c.getSimpleName() + " " + Modifier.toString(c.getModifiers()) + " " + c.getSuperclass().getSimpleName());
        Object b = c.getDeclaredConstructor().newInstance();
        Object d = c.getConstructor(String.class, int.class).newInstance("made", 4);
        List<String> fields = new ArrayList<>();
        for (Field f : c.getDeclaredFields()) {
            f.setAccessible(true);
            fields.add(f.getType().getSimpleName() + " " + f.getName() + "=" + f.get(d));
        }
        Collections.sort(fields);
        System.out.println(fields);
        Field count = c.getDeclaredField("count");
        count.setAccessible(true);
        count.set(b, 11);
        System.out.println(count.getInt(b) + " " + c.getField("shared").get(b));
        System.out.println(c.getMethod("getCount").invoke(b) + " " + c.getMethod("setCount", int.class).invoke(b, 20) + " " + c.getMethod("getCount").invoke(b));
        System.out.println(c.getMethod("hello").invoke(b) + " " + c.getMethod("twice", int.class).invoke(null, 21));
        Method s = c.getDeclaredMethod("secret", String.class, long.class, char.class);
        s.setAccessible(true);
        System.out.println(s.invoke(b, "x", 5, 'y') + " " + s.getReturnType().getSimpleName() + " " + s.getParameterCount());
        try { c.getMethod("fail").invoke(b); }
        catch (InvocationTargetException e) { System.out.println("threw " + e.getCause().getMessage()); }
        try { c.getMethod("nothing"); }
        catch (NoSuchMethodException e) { System.out.println("no such method"); }
        System.out.println(int.class + " " + int[].class.getSimpleName() + " " + Integer.TYPE.isPrimitive() + " " + Runnable.class.isInterface());
    }

    static void time() {
        LocalDate d = LocalDate.of(2024, Month.JANUARY, 31);
        System.out.println(d + " " + d.plusMonths(1) + " " + d.plusDays(400) + " " + d.getDayOfWeek() + " " + d.getDayOfYear() + " " + d.isLeapYear());
        LocalDate e = LocalDate.parse("2027-03-15");
        System.out.println(d.until(e) + " " + ChronoUnit.DAYS.between(d, e) + " " + ChronoUnit.MONTHS.between(e, d) + " " + Period.between(e, d));
        LocalDateTime t = LocalDateTime.of(2026, 12, 31, 23, 59, 30);
        System.out.println(t + " " + t.plusSeconds(45) + " " + t.minusHours(25) + " " + t.withNano(5000000));
        Duration q = Duration.ofSeconds(90061, 5);
        System.out.println(q + " " + q.toHours() + " " + q.toMinutesPart() + " " + q.negated() + " " + Duration.between(t, t.plusDays(1).plusNanos(1)));
        for (String p : new String[] {"dd/MM/yyyy HH:mm:ss", "EEEE, MMMM d, yyyy h:mm a", "EEE d MMM yy 'at' HH'h'", "D SSS n"})
            System.out.println(DateTimeFormatter.ofPattern(p, Locale.US).format(t));
        System.out.println(t.format(DateTimeFormatter.ISO_LOCAL_DATE) + " " + t.format(DateTimeFormatter.ISO_DATE_TIME));
        System.out.println(LocalDateTime.parse("15/03/2027 08:05", DateTimeFormatter.ofPattern("dd/MM/yyyy HH:mm")) + " " + LocalTime.parse("10:15:30.5"));
        try { LocalDate.parse("2027-02-30"); }
        catch (DateTimeParseException x) { System.out.println("bad date"); }
        try { LocalDate.of(2025, 2, 29); }
        catch (DateTimeException x) { System.out.println(x.getMessage()); }
        Instant i = Instant.ofEpochSecond(1_800_000_000L);
        System.out.println(i + " " + i.plus(2, ChronoUnit.DAYS) + " " + Instant.parse("2027-06-01T12:00:00Z").getEpochSecond());
        ZonedDateTime z = i.atZone(ZoneId.of("America/New_York"));
        System.out.println(z + " " + z.withZoneSameInstant(ZoneId.of("Asia/Kolkata")) + " " + z.plusDays(100).getOffset());
        System.out.println(ZonedDateTime.of(LocalDateTime.of(2027, 3, 14, 2, 30), ZoneId.of("America/New_York")));
        System.out.println(ZoneId.systemDefault() + " " + (LocalDate.now().getYear() > 2000));
        System.out.println(DayOfWeek.MONDAY.plus(-1) + " " + Month.MARCH.getDisplayName(TextStyle.SHORT, Locale.US) + " " + Month.of(2).length(true));
        System.out.println(new java.util.Date(0).toInstant());
    }

    static void widgets() {
        JTextArea a = new JTextArea("hello world\nsecond line");
        a.select(6, 11);
        System.out.println(a.getSelectedText() + " " + a.getSelectionStart() + " " + a.getSelectionEnd());
        a.replaceSelection("there");
        System.out.println(a.getText().replace('\n', '|') + " " + a.getCaretPosition());
        a.selectAll();
        System.out.println(a.getSelectedText().length());

        DefaultListModel<String> items = new DefaultListModel<>();
        for (String s : new String[] {"ant", "bee", "cat", "dog"}) items.addElement(s);
        JList<String> list = new JList<>(items);
        list.addListSelectionListener(e -> System.out.println("list " + e.getFirstIndex() + "-" + e.getLastIndex()));
        list.setSelectedIndex(1);
        list.addSelectionInterval(3, 3);
        System.out.println(list.getSelectedValue() + " " + list.getSelectedValuesList() + " " + Arrays.toString(list.getSelectedIndices()));
        items.remove(3);
        System.out.println(items + " " + items.getSize());

        DefaultTableModel model = new DefaultTableModel(new Object[][] {{"b", 2}, {"a", 1}}, new Object[] {"name", "n"});
        JTable table = new JTable(model);
        model.addTableModelListener(e -> System.out.println("table " + e.getType() + " " + e.getFirstRow() + " " + e.getColumn()));
        model.addRow(new Object[] {"c", 3});
        table.setValueAt("z", 0, 0);
        table.setRowSelectionInterval(1, 2);
        System.out.println(table.getRowCount() + " " + table.getColumnName(1) + " " + table.getValueAt(0, 0) + " " + table.getSelectedRow() + " " + table.getSelectedRowCount());

        DefaultMutableTreeNode root = new DefaultMutableTreeNode("root"), left = new DefaultMutableTreeNode("left");
        root.add(left);
        left.add(new DefaultMutableTreeNode("leaf"));
        root.add(new DefaultMutableTreeNode("right"));
        JTree tree = new JTree(root);
        tree.addTreeSelectionListener(e -> System.out.println("tree " + e.getPath()));
        tree.expandRow(1);
        tree.setSelectionRow(2);
        System.out.println(tree.getRowCount() + " " + tree.getLastSelectedPathComponent() + " " + left.isLeaf() + " " + root.getChildCount());
    }

    static void midi() throws Exception {
        byte[] file = {'M', 'T', 'h', 'd', 0, 0, 0, 6, 0, 1, 0, 2, 0, 96,
            'M', 'T', 'r', 'k', 0, 0, 0, 11, 0, (byte) 255, 81, 3, 7, (byte) 161, 32, 0, (byte) 255, 47, 0,
            'M', 'T', 'r', 'k', 0, 0, 0, 21, 0, (byte) 192, 5, 0, (byte) 144, 60, 100, 48, 64, 90, 48, (byte) 128, 60, 0, 0, 64, 0, 0, (byte) 255, 47, 0};
        Sequence s = MidiSystem.getSequence(new java.io.ByteArrayInputStream(file));
        System.out.println(s.getResolution() + " " + s.getTickLength() + " " + s.getMicrosecondLength() + " " + s.getTracks().length);
        for (javax.sound.midi.Track t : s.getTracks())
            for (int i = 0; i < t.size(); i++) System.out.println(t.get(i).getTick() + " " + Arrays.toString(t.get(i).getMessage().getMessage()));
        javax.sound.midi.Track extra = s.createTrack();
        extra.add(new MidiEvent(new ShortMessage(ShortMessage.NOTE_ON, 9, 36, 100), 200));
        System.out.println(extra.size() + " " + extra.ticks() + " " + s.getTickLength());
        s.deleteTrack(extra);
        Sequencer player = MidiSystem.getSequencer(false);
        player.open();
        player.setSequence(s);
        Object done = new Object();
        boolean[] ended = new boolean[1];
        player.addMetaEventListener(m -> {
            System.out.println("meta " + m.getType());
            if (m.getType() == 47) synchronized (done) { ended[0] = true; done.notifyAll(); }
        });
        System.out.println(player.getTempoInBPM() + " " + player.getMicrosecondLength());
        player.setTempoFactor(4);
        player.start();
        synchronized (done) { while (!ended[0]) done.wait(5000); }
        System.out.println("ended");
        player.close();
    }

    public static void main(String[] args) throws Exception {
        reflect();
        time();
        widgets();
        midi();
        annotations();
        proxies();
        library();
    }
}
