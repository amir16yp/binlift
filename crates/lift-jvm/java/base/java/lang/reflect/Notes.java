package java.lang.reflect;
import java.lang.annotation.Annotation;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
/** Reads what the lifter writes of annotations and of generic signatures. */
public final class Notes {
    private final String s;
    private int at;
    private final HashMap<String, Variable> variables;
    private final GenericDeclaration declaring;
    private Notes(String s, GenericDeclaration declaring, HashMap<String, Variable> variables) {
        this.s = s;
        this.declaring = declaring;
        this.variables = variables;
    }

    /* ---- annotations ---- */

    static native Object newArray(String descriptor, int length);

    private String token() {
        int from = at;
        while (at < s.length() && s.charAt(at) != ',' && s.charAt(at) != ';') at++;
        String t = s.substring(from, at);
        if (at < s.length() && s.charAt(at) == ',') at++;
        if (t.indexOf('%') < 0) return t;
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < t.length(); i++) {
            if (t.charAt(i) != '%') { b.append(t.charAt(i)); continue; }
            b.append((char) Integer.parseInt(t.substring(i + 1, i + 5), 16));
            i += 4;
        }
        return b.toString();
    }
    private ArrayList<Annotation> list() {
        int n = Integer.parseInt(token());
        ArrayList<Annotation> out = new ArrayList<>();
        for (int i = 0; i < n; i++) {
            Annotation a = (Annotation) value(null);
            if (a != null) out.add(a);
        }
        return out;
    }
    public static Annotation[] annotations(String s) {
        if (s.equals("-")) return new Annotation[0];
        return new Notes(s, null, null).list().toArray(new Annotation[0]);
    }
    public static Annotation[][] parameters(String s, int count) {
        Annotation[][] out = new Annotation[count][0];
        if (s.equals("-")) return out;
        Notes n = new Notes(s, null, null);
        ArrayList<Annotation[]> lists = new ArrayList<>();
        while (n.at < s.length()) {
            lists.add(n.list().toArray(new Annotation[0]));
            if (n.at < s.length() && s.charAt(n.at) == ';') n.at++;
        }
        /* The parameters that the compiler adds, at the front, have none. */
        for (int i = 0; i < lists.size() && i < count; i++) out[count - 1 - i] = lists.get(lists.size() - 1 - i);
        return out;
    }
    public static Object one(String s, Class<?> type) { return new Notes(s, null, null).value(type); }

    /* `type` is what the annotation's method returns, where that is known. */
    @SuppressWarnings("unchecked") private Object value(Class<?> type) {
        String t = token();
        char tag = t.charAt(0);
        String rest = t.substring(1);
        switch (tag) {
            case 'B': return Byte.valueOf((byte) Long.parseLong(rest));
            case 'C': return Character.valueOf((char) Long.parseLong(rest));
            case 'S': return Short.valueOf((short) Long.parseLong(rest));
            case 'I': return Integer.valueOf((int) Long.parseLong(rest));
            case 'J': return Long.valueOf(Long.parseLong(rest));
            case 'Z': return Boolean.valueOf(!rest.equals("0"));
            case 'F': return Float.valueOf(Float.intBitsToFloat((int) Long.parseLong(rest)));
            case 'D': return Double.valueOf(Double.longBitsToDouble(Long.parseLong(rest)));
            case 's': return rest;
            case 'c': return Class.of(rest);
            case 'e': {
                Class<?> of = Class.of(rest);
                String name = token();
                for (Object c : of.getEnumConstants()) if (((Enum<?>) c).name().equals(name)) return c;
                return null;
            }
            case '[': {
                int n = Integer.parseInt(rest);
                Object[] got = new Object[n];
                Class<?> element = type == null ? null : type.getComponentType();
                for (int i = 0; i < n; i++) got[i] = value(element);
                Object out = newArray(type.descriptor(), n);
                for (int i = 0; i < n; i++) Array.set(out, i, got[i]);
                return out;
            }
            default: {
                Class<?> kind = Class.of(rest);
                int n = Integer.parseInt(token());
                LinkedHashMap<String, Object> set = new LinkedHashMap<>();
                HashMap<String, Method> methods = new HashMap<>();
                if (kind != null) for (Method m : kind.getDeclaredMethods()) methods.put(m.getName(), m);
                for (int i = 0; i < n; i++) {
                    String name = token();
                    Method m = methods.get(name);
                    set.put(name, value(m == null ? null : m.getReturnType()));
                }
                if (kind == null) return null;
                LinkedHashMap<String, Object> all = new LinkedHashMap<>();
                for (Method m : kind.getDeclaredMethods()) {
                    if (Modifier.isStatic(m.getModifiers())) continue;
                    all.put(m.getName(), set.containsKey(m.getName()) ? set.get(m.getName()) : m.getDefaultValue());
                }
                return Proxy.newProxyInstance(null, new Class<?>[] {kind}, new AnnotationValues(kind, all));
            }
        }
    }

    /* ---- generic signatures ---- */

    private Type type() {
        char c = s.charAt(at++);
        if (c == '[') {
            Type of = type();
            return of instanceof Class ? Class.of(((Class<?>) of).descriptorOfArray()) : new GenericArray(of);
        }
        if (c == 'T') {
            int end = s.indexOf(';', at);
            String name = s.substring(at, end);
            at = end + 1;
            Variable v = variables.get(name);
            return v != null ? v : new Variable(name, declaring);
        }
        if (c != 'L') return Class.of(String.valueOf(c));
        StringBuilder name = new StringBuilder();
        ArrayList<Type> arguments = new ArrayList<>();
        while (true) {
            char d = s.charAt(at++);
            if (d == ';') break;
            if (d == '.') { name.append('$'); arguments.clear(); }
            else if (d == '<') {
                while (s.charAt(at) != '>') {
                    char w = s.charAt(at);
                    if (w == '*') { at++; arguments.add(new Wildcard(Object.class, null)); }
                    else if (w == '+') { at++; arguments.add(new Wildcard(type(), null)); }
                    else if (w == '-') { at++; arguments.add(new Wildcard(Object.class, type())); }
                    else arguments.add(type());
                }
                at++;
            } else name.append(d);
        }
        Class<?> raw = Class.of("L" + name + ";");
        return arguments.isEmpty() ? raw : new Parameterized(raw, arguments.toArray(new Type[0]));
    }
    /* `<name:bound:bound...>` */
    private ArrayList<Variable> declarations() {
        ArrayList<Variable> out = new ArrayList<>();
        if (at >= s.length() || s.charAt(at) != '<') return out;
        at++;
        while (s.charAt(at) != '>') {
            int colon = s.indexOf(':', at);
            Variable v = new Variable(s.substring(at, colon), declaring);
            variables.put(v.name, v);
            out.add(v);
            at = colon;
            ArrayList<Type> bounds = new ArrayList<>();
            while (s.charAt(at) == ':') {
                at++;
                if (s.charAt(at) != ':' && s.charAt(at) != '>') bounds.add(type());
            }
            v.bounds = bounds.toArray(new Type[0]);
        }
        at++;
        return out;
    }

    /** What a signature declares and then lists: a class's superclass and interfaces, or a method's parameters and result. */
    public static final class Signature {
        public final TypeVariable<?>[] variables;
        public final Type[] types;
        public final Type result;
        Signature(TypeVariable<?>[] v, Type[] t, Type r) { variables = v; types = t; result = r; }
    }
    public static Signature signature(String s, GenericDeclaration declaring, TypeVariable<?>[] outer) {
        HashMap<String, Variable> known = new HashMap<>();
        for (TypeVariable<?> v : outer) known.put(v.getName(), (Variable) v);
        Notes n = new Notes(s, declaring, known);
        TypeVariable<?>[] declared = n.declarations().toArray(new TypeVariable<?>[0]);
        ArrayList<Type> types = new ArrayList<>();
        Type result = null;
        if (n.at < s.length() && s.charAt(n.at) == '(') {
            n.at++;
            while (s.charAt(n.at) != ')') types.add(n.type());
            n.at++;
            result = n.type();
        } else while (n.at < s.length() && s.charAt(n.at) != '^') types.add(n.type());
        return new Signature(declared, types.toArray(new Type[0]), result);
    }

    private static String names(Type[] all, String between) {
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < all.length; i++) b.append(i > 0 ? between : "").append(all[i].getTypeName());
        return b.toString();
    }
    private static final class Variable implements TypeVariable<GenericDeclaration> {
        final String name;
        final GenericDeclaration of;
        Type[] bounds = {Object.class};
        Variable(String name, GenericDeclaration of) { this.name = name; this.of = of; }
        public String getName() { return name; }
        public Type[] getBounds() { return bounds.clone(); }
        public GenericDeclaration getGenericDeclaration() { return of; }
        public String toString() { return name; }
        public boolean equals(Object o) { return o instanceof Variable && ((Variable) o).name.equals(name) && java.util.Objects.equals(((Variable) o).of, of); }
        public int hashCode() { return name.hashCode(); }
    }
    private static final class Parameterized implements ParameterizedType {
        private final Class<?> raw;
        private final Type[] arguments;
        Parameterized(Class<?> raw, Type[] arguments) { this.raw = raw; this.arguments = arguments; }
        public Type[] getActualTypeArguments() { return arguments.clone(); }
        public Type getRawType() { return raw; }
        public Type getOwnerType() {
            String n = raw.getName();
            int dollar = n.lastIndexOf('$');
            return dollar < 0 ? null : Class.of("L" + n.substring(0, dollar) + ";");
        }
        public String toString() { return raw.getName() + "<" + names(arguments, ", ") + ">"; }
        public boolean equals(Object o) {
            return o instanceof ParameterizedType && ((ParameterizedType) o).getRawType() == raw && java.util.Arrays.equals(((ParameterizedType) o).getActualTypeArguments(), arguments);
        }
        public int hashCode() { return raw.hashCode() ^ java.util.Arrays.hashCode(arguments); }
    }
    private static final class Wildcard implements WildcardType {
        private final Type upper, lower;
        Wildcard(Type upper, Type lower) { this.upper = upper; this.lower = lower; }
        public Type[] getUpperBounds() { return new Type[] {upper}; }
        public Type[] getLowerBounds() { return lower == null ? new Type[0] : new Type[] {lower}; }
        public String toString() { return lower != null ? "? super " + lower.getTypeName() : upper == Object.class ? "?" : "? extends " + upper.getTypeName(); }
    }
    private static final class GenericArray implements GenericArrayType {
        private final Type of;
        GenericArray(Type of) { this.of = of; }
        public Type getGenericComponentType() { return of; }
        public String toString() { return of.getTypeName() + "[]"; }
    }
}
