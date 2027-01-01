package java.lang;
public abstract class Enum<E extends Enum<E>> implements Comparable<E> {
    private final String name;
    private final int ordinal;
    protected Enum(String name, int ordinal) { this.name = name; this.ordinal = ordinal; }
    public final String name() { return name; }
    public final int ordinal() { return ordinal; }
    public String toString() { return name; }
    @SuppressWarnings("unchecked") public final Class<E> getDeclaringClass() {
        Class<?> c = getClass();
        return (Class<E>) (c.getSuperclass() == Enum.class ? c : c.getSuperclass());
    }
    public static <T extends Enum<T>> T valueOf(Class<T> type, String name) {
        for (T e : type.getEnumConstants()) if (e.name().equals(name)) return e;
        throw new IllegalArgumentException("No enum constant " + type.getCanonicalName() + "." + name);
    }
    public final int compareTo(E o) { return ordinal - ((Enum<?>) o).ordinal; }
}
