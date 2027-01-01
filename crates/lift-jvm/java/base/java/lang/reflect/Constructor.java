package java.lang.reflect;
public final class Constructor<T> extends Executable {
    public Constructor(Class<T> owner, int index, int flags, String desc, String signature, String notes, String parameterNotes) {
        super(owner, index, flags, desc, signature, notes, parameterNotes);
    }
    public String getName() { return owner.getName(); }
    @SuppressWarnings("unchecked") public T newInstance(Object... args) throws InstantiationException, IllegalAccessException, InvocationTargetException {
        if (index < 0) return (T) owner.newInstance();
        if (Modifier.isAbstract(owner.getModifiers())) throw new InstantiationException(owner.getName());
        return (T) run(null, args);
    }
    public String toString() {
        String m = Modifier.toString(flags & ~0x80);
        return (m.isEmpty() ? "" : m + " ") + owner.getTypeName() + parameterNames();
    }
}
