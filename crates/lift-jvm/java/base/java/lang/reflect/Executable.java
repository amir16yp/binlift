package java.lang.reflect;
import java.lang.annotation.Annotation;
public abstract class Executable extends AccessibleObject implements Member, GenericDeclaration {
    final Class<?> owner;
    final int index, flags;
    final String desc;
    private final String signature, parameterNotes;
    private Notes.Signature generic;
    Executable(Class<?> owner, int index, int flags, String desc, String signature, String notes, String parameterNotes) {
        this.owner = owner; this.index = index; this.flags = flags; this.desc = desc; this.signature = signature; this.notes = notes; this.parameterNotes = parameterNotes;
    }
    public int getModifiers() { return flags; }
    public Class<?> getDeclaringClass() { return owner; }
    public boolean takes(String parameters) { return desc.startsWith(parameters); }
    public Class<?>[] getParameterTypes() {
        java.util.ArrayList<Class<?>> out = new java.util.ArrayList<>();
        for (int at = 1; desc.charAt(at) != ')';) {
            int from = at;
            while (desc.charAt(at) == '[') at++;
            if (desc.charAt(at) == 'L') at = desc.indexOf(';', at);
            at++;
            out.add(Class.of(desc.substring(from, at)));
        }
        return out.toArray(new Class<?>[0]);
    }
    public int getParameterCount() { return getParameterTypes().length; }
    private Notes.Signature generic() {
        if (generic == null && !signature.equals("-")) generic = Notes.signature(signature, this, owner.getTypeParameters());
        return generic;
    }
    public TypeVariable<?>[] getTypeParameters() { return generic() == null ? new TypeVariable<?>[0] : generic().variables.clone(); }
    public Type[] getGenericParameterTypes() {
        if (generic() == null || generic().types.length != getParameterCount()) return getParameterTypes();
        return generic().types.clone();
    }
    Type genericResult() { return generic() == null ? null : generic().result; }
    public Annotation[][] getParameterAnnotations() { return Notes.parameters(parameterNotes, getParameterCount()); }
    public Parameter[] getParameters() {
        Class<?>[] types = getParameterTypes();
        Type[] generics = getGenericParameterTypes();
        Annotation[][] all = getParameterAnnotations();
        Parameter[] out = new Parameter[types.length];
        for (int i = 0; i < out.length; i++) out[i] = new Parameter(this, i, types[i], generics[i], all[i]);
        return out;
    }
    String parameterNames() {
        StringBuilder b = new StringBuilder("(");
        for (Class<?> t : getParameterTypes()) b.append(b.length() > 1 ? "," : "").append(t.getTypeName());
        return b.append(')').toString();
    }
    Object run(Object self, Object[] args) throws InvocationTargetException {
        Class<?>[] types = getParameterTypes();
        if (args == null) args = new Object[0];
        if (args.length != types.length) throw new IllegalArgumentException("wrong number of arguments: " + args.length + " expected: " + types.length);
        for (int i = 0; i < args.length; i++)
            if (types[i].isPrimitive() ? args[i] == null : args[i] != null && !types[i].isInstance(args[i]))
                throw new IllegalArgumentException("argument type mismatch");
        try { return owner.reach(index, self, args); }
        catch (Throwable t) { throw new InvocationTargetException(t); }
    }
}
