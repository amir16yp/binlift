package java.lang.reflect;
public final class Method extends Executable {
    private final String name, fallback;
    public Method(Class<?> owner, int index, int flags, String name, String desc, String signature, String notes, String parameterNotes, String fallback) {
        super(owner, index, flags, desc, signature, notes, parameterNotes);
        this.name = name;
        this.fallback = fallback;
    }
    public String getName() { return name; }
    public Class<?> getReturnType() { return Class.of(desc.substring(desc.indexOf(')') + 1)); }
    public Type getGenericReturnType() { return genericResult() != null ? genericResult() : getReturnType(); }
    /** What an annotation's method gives where nothing is written. */
    public Object getDefaultValue() { return fallback.equals("-") ? null : Notes.one(fallback, getReturnType()); }
    public boolean isDefault() { return (flags & (Modifier.ABSTRACT | Modifier.STATIC | Modifier.PUBLIC)) == Modifier.PUBLIC && owner.isInterface(); }
    public String signature() { return name + desc; }
    public Object invoke(Object self, Object... args) throws IllegalAccessException, InvocationTargetException {
        if (!Modifier.isStatic(flags)) {
            if (self == null) throw new NullPointerException();
            if (!owner.isInstance(self)) throw new IllegalArgumentException("object is not an instance of declaring class");
        }
        return run(self, args);
    }
    public String toString() {
        String m = Modifier.toString(flags & ~0x80);
        return (m.isEmpty() ? "" : m + " ") + getReturnType().getTypeName() + " " + owner.getTypeName() + "." + name + parameterNames();
    }
}
