package java.lang.reflect;
import java.util.Arrays;
import java.util.LinkedHashMap;
/** What answers for an annotation. */
final class AnnotationValues implements InvocationHandler {
    private final Class<?> type;
    private final LinkedHashMap<String, Object> values;
    AnnotationValues(Class<?> type, LinkedHashMap<String, Object> values) { this.type = type; this.values = values; }
    public Object invoke(Object proxy, Method m, Object[] args) throws Throwable {
        String name = m.getName();
        if (name.equals("equals") && args != null) return equal(args[0]);
        if (name.equals("hashCode")) {
            int h = 0;
            for (String k : values.keySet()) h += 127 * k.hashCode() ^ hash(values.get(k));
            return h;
        }
        if (name.equals("toString")) return text();
        if (name.equals("annotationType")) return type;
        Object v = values.get(name);
        return v != null && v.getClass().isArray() ? copy(v) : v;
    }
    private static Object copy(Object a) {
        int n = Array.getLength(a);
        Object out = Array.newInstance(a.getClass().getComponentType(), n);
        for (int i = 0; i < n; i++) Array.set(out, i, Array.get(a, i));
        return out;
    }
    private boolean equal(Object o) throws Throwable {
        if (!type.isInstance(o)) return false;
        for (Method m : type.getDeclaredMethods()) {
            if (Modifier.isStatic(m.getModifiers())) continue;
            if (!same(values.get(m.getName()), m.invoke(o))) return false;
        }
        return true;
    }
    private static boolean same(Object a, Object b) {
        if (a == null || !a.getClass().isArray()) return java.util.Objects.equals(a, b);
        int n = Array.getLength(a);
        if (b == null || Array.getLength(b) != n) return false;
        for (int i = 0; i < n; i++) if (!java.util.Objects.equals(Array.get(a, i), Array.get(b, i))) return false;
        return true;
    }
    private static int hash(Object v) {
        if (v == null || !v.getClass().isArray()) return java.util.Objects.hashCode(v);
        int h = 1;
        for (int i = 0; i < Array.getLength(v); i++) h = 31 * h + java.util.Objects.hashCode(Array.get(v, i));
        return h;
    }
    private static String show(Object v) {
        if (v instanceof String) return "\"" + ((String) v).replace("\\", "\\\\").replace("\"", "\\\"").replace("\n", "\\n") + "\"";
        if (v instanceof Character) return "'" + v + "'";
        if (v instanceof Long) return v + "L";
        if (v instanceof Float) return v + "f";
        if (v instanceof Class) return ((Class<?>) v).getCanonicalName() + ".class";
        if (v instanceof Enum) return ((Enum<?>) v).name();
        if (v != null && v.getClass().isArray()) {
            StringBuilder b = new StringBuilder("{");
            for (int i = 0; i < Array.getLength(v); i++) b.append(i > 0 ? ", " : "").append(show(Array.get(v, i)));
            return b.append('}').toString();
        }
        return String.valueOf(v);
    }
    private String text() {
        StringBuilder b = new StringBuilder("@").append(type.getCanonicalName()).append('(');
        boolean first = true;
        for (String k : values.keySet()) {
            b.append(first ? "" : ", ");
            first = false;
            if (values.size() > 1 || !k.equals("value")) b.append(k).append('=');
            b.append(show(values.get(k)));
        }
        return b.append(')').toString();
    }
}
