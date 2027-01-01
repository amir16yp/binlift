package java.lang;
import java.lang.annotation.Annotation;
import java.lang.reflect.*;
import java.util.ArrayList;
import java.util.HashSet;
public final class Class<T> implements Type, GenericDeclaration {
    private String name;
    private long handle;
    public String getName() { return name; }
    public String getCanonicalName() { return name.replace('$', '.'); }
    public String getSimpleName() { if (isArray()) return getComponentType().getSimpleName() + "[]"; return name.substring(Math.max(name.lastIndexOf('.'), name.lastIndexOf('$')) + 1); }
    public String getPackageName() { return name.substring(0, Math.max(name.lastIndexOf('.'), 0)); }
    public boolean desiredAssertionStatus() { return false; }
    public String toString() { return (isPrimitive() ? "" : isInterface() ? "interface " : "class ") + name; }
    private static native Class<?> forName0(String name);
    public static Class<?> forName(String name) throws ClassNotFoundException {
        Class<?> c = forName0(name);
        if (c == null) throw new ClassNotFoundException(name);
        return c;
    }
    private native Object newInstance0();
    @SuppressWarnings("unchecked") public T newInstance() throws InstantiationException {
        Object o = newInstance0();
        if (o == null) throw new InstantiationException(name);
        return (T) o;
    }

    /* ---- reflection: the classes of the program list their members. ---- */
    private Member[] all;
    private native String members();
    private native Object invoke(int index, Object self, Object[] args);
    public Object reach(int index, Object self, Object[] args) { return invoke(index, self, args); }
    private Member[] declared() {
        if (all != null) return all;
        String list = members();
        if (list == null) return all = new Member[0];
        String[] lines = list.split("\n");
        /* The first line is of the class itself. */
        all = new Member[lines.length - 1];
        for (int i = 0; i < all.length; i++) {
            String[] p = lines[i + 1].split(" ");
            int flags = Integer.parseInt(p[1]);
            all[i] = p[0].equals("F") ? new Field(this, i, flags, p[2], p[3], p[4], p[5])
                : p[0].equals("M") ? new Method(this, i, flags, p[2], p[3], p[4], p[5], p[6], p[7])
                : new Constructor<T>(this, i, flags, p[3], p[4], p[5], p[6]);
        }
        return all;
    }

    /* ---- annotations and generics ---- */
    private String[] own;
    private String own(int part) {
        if (own == null) {
            String list = members();
            own = list == null ? new String[] {"T", "0", ".", ".", "-", "-"} : list.substring(0, list.indexOf('\n')).split(" ");
        }
        return own[part];
    }
    public Annotation[] getDeclaredAnnotations() { return Notes.annotations(own(5)); }
    public Annotation[] getAnnotations() {
        ArrayList<Annotation> out = new ArrayList<>();
        HashSet<Class<?>> seen = new HashSet<>();
        for (Class<?> c = this; c != null; c = c.getSuperclass())
            for (Annotation a : c.getDeclaredAnnotations())
                if ((c == this || a.annotationType().isAnnotationPresent(java.lang.annotation.Inherited.class)) && seen.add(a.annotationType())) out.add(a);
        return out.toArray(new Annotation[0]);
    }
    private Notes.Signature generic;
    private Notes.Signature generic() {
        if (generic == null && !own(4).equals("-")) generic = Notes.signature(own(4), this, new TypeVariable<?>[0]);
        return generic;
    }
    public TypeVariable<?>[] getTypeParameters() { return generic() == null ? new TypeVariable<?>[0] : generic().variables.clone(); }
    public Type getGenericSuperclass() {
        if (generic() == null || getSuperclass() == null) return getSuperclass();
        return generic().types[0];
    }
    public Type[] getGenericInterfaces() {
        if (generic() == null) return getInterfaces();
        /* A signature has the superclass first, which for an interface is Object. */
        return java.util.Arrays.copyOfRange(generic().types, 1, generic().types.length);
    }
    public String getTypeName() { return isArray() ? getComponentType().getTypeName() + "[]" : name; }
    public boolean isAnnotation() { return handle != 0 && (getModifiers() & 0x2000) != 0; }
    public Field[] getDeclaredFields() {
        ArrayList<Field> out = new ArrayList<>();
        for (Member m : declared()) if (m instanceof Field) out.add((Field) m);
        return out.toArray(new Field[0]);
    }
    public Method[] getDeclaredMethods() {
        ArrayList<Method> out = new ArrayList<>();
        for (Member m : declared()) if (m instanceof Method) out.add((Method) m);
        return out.toArray(new Method[0]);
    }
    public Constructor<?>[] getDeclaredConstructors() {
        ArrayList<Constructor<?>> out = new ArrayList<>();
        for (Member m : declared()) if (m instanceof Constructor) out.add((Constructor<?>) m);
        return out.toArray(new Constructor<?>[0]);
    }
    public Constructor<?>[] getConstructors() {
        ArrayList<Constructor<?>> out = new ArrayList<>();
        for (Constructor<?> c : getDeclaredConstructors()) if (Modifier.isPublic(c.getModifiers())) out.add(c);
        return out.toArray(new Constructor<?>[0]);
    }
    public Field[] getFields() {
        ArrayList<Field> out = new ArrayList<>();
        for (Class<?> c = this; c != null; c = c.getSuperclass())
            for (Field f : c.getDeclaredFields()) if (Modifier.isPublic(f.getModifiers())) out.add(f);
        return out.toArray(new Field[0]);
    }
    public Method[] getMethods() {
        ArrayList<Method> out = new ArrayList<>();
        HashSet<String> seen = new HashSet<>();
        ArrayList<Class<?>> from = new ArrayList<>();
        for (Class<?> c = this; c != null; c = c.getSuperclass()) from.add(c);
        for (int i = 0; i < from.size(); i++) {
            for (Method m : from.get(i).getDeclaredMethods()) if (Modifier.isPublic(m.getModifiers()) && seen.add(m.signature())) out.add(m);
            for (Class<?> face : from.get(i).getInterfaces()) from.add(face);
        }
        return out.toArray(new Method[0]);
    }
    public Field getDeclaredField(String n) throws NoSuchFieldException {
        for (Field f : getDeclaredFields()) if (f.getName().equals(n)) return f;
        throw new NoSuchFieldException(n);
    }
    public Field getField(String n) throws NoSuchFieldException {
        for (Field f : getFields()) if (f.getName().equals(n)) return f;
        throw new NoSuchFieldException(n);
    }
    private static String describe(Class<?>[] types) {
        StringBuilder b = new StringBuilder("(");
        if (types != null) for (Class<?> t : types) b.append(t.descriptor());
        return b.append(')').toString();
    }
    public String descriptor() {
        if (handle == 0) return name.equals("int") ? "I" : name.equals("long") ? "J" : name.equals("double") ? "D" : name.equals("float") ? "F"
            : name.equals("boolean") ? "Z" : name.equals("char") ? "C" : name.equals("byte") ? "B" : name.equals("short") ? "S" : "V";
        String n = name.replace('.', '/');
        return isArray() ? n : "L" + n + ";";
    }
    public Method getDeclaredMethod(String n, Class<?>... types) throws NoSuchMethodException {
        String want = describe(types);
        for (Method m : getDeclaredMethods()) if (m.getName().equals(n) && m.takes(want)) return m;
        throw new NoSuchMethodException(getName() + "." + n + want);
    }
    public Method getMethod(String n, Class<?>... types) throws NoSuchMethodException {
        String want = describe(types);
        for (Method m : getMethods()) if (m.getName().equals(n) && m.takes(want)) return m;
        throw new NoSuchMethodException(getName() + "." + n + want);
    }
    @SuppressWarnings("unchecked") public Constructor<T> getDeclaredConstructor(Class<?>... types) throws NoSuchMethodException {
        String want = describe(types);
        for (Constructor<?> c : getDeclaredConstructors()) if (c.takes(want)) return (Constructor<T>) c;
        /* The library's classes are only made without arguments. */
        if (want.equals("()") && members() == null) return new Constructor<T>(this, -1, 1, "()V", "-", "-", "-");
        throw new NoSuchMethodException(getName() + ".<init>" + want);
    }
    public Constructor<T> getConstructor(Class<?>... types) throws NoSuchMethodException { return getDeclaredConstructor(types); }

    public static final Class<?> INT = new Class<>("int"), LONG = new Class<>("long"), DOUBLE = new Class<>("double"), FLOAT = new Class<>("float"),
        BOOLEAN = new Class<>("boolean"), CHAR = new Class<>("char"), BYTE = new Class<>("byte"), SHORT = new Class<>("short"), VOID = new Class<>("void");
    private Class(String primitive) { name = primitive; }
    public static Class<?> of(String d) {
        switch (d.charAt(0)) {
            case 'I': return INT; case 'J': return LONG; case 'D': return DOUBLE; case 'F': return FLOAT; case 'Z': return BOOLEAN;
            case 'C': return CHAR; case 'B': return BYTE; case 'S': return SHORT; case 'V': return VOID;
            case 'L': return forName0(d.substring(1, d.length() - 1).replace('/', '.'));
            default: return forName0(d.replace('/', '.'));
        }
    }
    public boolean isPrimitive() { return handle == 0; }
    public String descriptorOfArray() { return "[" + descriptor(); }
    public boolean isArray() { return name.charAt(0) == '['; }
    private native Class<?> component();
    public Class<?> getComponentType() { return !isArray() ? null : name.length() == 2 ? of(name.substring(1)) : component(); }
    public native int getModifiers();
    public boolean isInterface() { return handle != 0 && (getModifiers() & Modifier.INTERFACE) != 0; }
    public native Class<?>[] getInterfaces();
    public native T[] getEnumConstants();
    public boolean isEnum() { return getEnumConstants() != null; }
    public native Class<? super T> getSuperclass();
    public native boolean isInstance(Object o);
    public native boolean isAssignableFrom(Class<?> from);
    @SuppressWarnings("unchecked") public T cast(Object o) {
        if (o != null && !isInstance(o)) throw new ClassCastException(name);
        return (T) o;
    }
    public ClassLoader getClassLoader() { return ClassLoader.getSystemClassLoader(); }
    private static native byte[] resource(String path);
    private String path(String n) {
        if (n.startsWith("/")) return n.substring(1);
        int dot = name.lastIndexOf('.');
        return dot < 0 ? n : name.substring(0, dot).replace('.', '/') + "/" + n;
    }
    public java.net.URL getResource(String n) {
        String p = path(n);
        byte[] b = resource(p);
        return b == null ? null : new java.net.URL("resource:/" + p, b);
    }
    public java.io.InputStream getResourceAsStream(String n) {
        byte[] b = resource(path(n));
        return b == null ? null : new java.io.ByteArrayInputStream(b);
    }
    static byte[] find(String path) { return resource(path); }
    private static native String resourceNames();
    /* There is no jar: what stands for it is an archive of the resources. */
    private static java.security.ProtectionDomain domain;
    public java.security.ProtectionDomain getProtectionDomain() {
        if (domain == null) {
            java.io.ByteArrayOutputStream zip = new java.io.ByteArrayOutputStream();
            for (String n : resourceNames().split("\n")) {
                if (n.isEmpty()) continue;
                byte[] name = n.getBytes(), data = resource(n);
                int size = data == null ? 0 : data.length;
                int[] head = {0x04034b50, 4, 20, 2, 0, 2, 0, 2, 0, 4, 0, 4, size, 4, size, 4, name.length, 2, 0, 2};
                zip.write(0x50); zip.write(0x4b); zip.write(3); zip.write(4);
                for (int i = 2; i < head.length; i += 2)
                    for (int k = 0; k < head[i + 1]; k++) zip.write(head[i] >> 8 * k);
                zip.write(name, 0, name.length);
                if (size > 0) zip.write(data, 0, size);
            }
            java.net.URL at = new java.net.URL("file:" + System.getProperty("user.dir") + "/program.jar", zip.toByteArray());
            domain = new java.security.ProtectionDomain(new java.security.CodeSource(at));
        }
        return domain;
    }
    public static Class<?> forName(String name, boolean initialize, ClassLoader loader) throws ClassNotFoundException { return forName(name); }
}
