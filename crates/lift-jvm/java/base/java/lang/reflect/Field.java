package java.lang.reflect;
public final class Field extends AccessibleObject implements Member {
    private final Class<?> owner;
    private final int index, flags;
    private final String name, desc;
    private final String signature;
    public Field(Class<?> owner, int index, int flags, String name, String desc, String signature, String notes) {
        this.owner = owner; this.index = index; this.flags = flags; this.name = name; this.desc = desc; this.signature = signature; this.notes = notes;
    }
    public Type getGenericType() {
        if (signature.equals("-")) return getType();
        return Notes.signature(signature, null, owner.getTypeParameters()).types[0];
    }
    public String getName() { return name; }
    public int getModifiers() { return flags; }
    public Class<?> getDeclaringClass() { return owner; }
    public Class<?> getType() { return Class.of(desc); }
    private void check(Object o) {
        if (Modifier.isStatic(flags)) return;
        if (o == null) throw new NullPointerException();
        if (!owner.isInstance(o)) throw new IllegalArgumentException("Can not get " + this + " on " + o.getClass().getName());
    }
    public Object get(Object o) throws IllegalAccessException { check(o); return owner.reach(index, o, null); }
    public void set(Object o, Object value) throws IllegalAccessException {
        check(o);
        try { owner.reach(index, o, new Object[] {value}); }
        catch (ClassCastException e) { throw new IllegalArgumentException("Can not set " + this + " to " + (value == null ? "null" : value.getClass().getName())); }
    }
    public int getInt(Object o) throws IllegalAccessException { Object v = get(o); return v instanceof Character ? (Character) v : ((Number) v).intValue(); }
    public long getLong(Object o) throws IllegalAccessException { return ((Number) get(o)).longValue(); }
    public double getDouble(Object o) throws IllegalAccessException { return ((Number) get(o)).doubleValue(); }
    public float getFloat(Object o) throws IllegalAccessException { return ((Number) get(o)).floatValue(); }
    public boolean getBoolean(Object o) throws IllegalAccessException { return (Boolean) get(o); }
    public void setInt(Object o, int v) throws IllegalAccessException { set(o, v); }
    public void setLong(Object o, long v) throws IllegalAccessException { set(o, v); }
    public void setDouble(Object o, double v) throws IllegalAccessException { set(o, v); }
    public void setBoolean(Object o, boolean v) throws IllegalAccessException { set(o, v); }
    public String toString() { return Modifier.toString(flags) + (flags == 0 ? "" : " ") + getType().getTypeName() + " " + owner.getTypeName() + "." + name; }
}
