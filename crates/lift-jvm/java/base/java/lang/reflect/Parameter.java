package java.lang.reflect;
import java.lang.annotation.Annotation;
/** Without the compiler's -parameters, which keeps their names. */
public final class Parameter implements AnnotatedElement {
    private final Executable of;
    private final int index;
    private final Class<?> type;
    private final Type generic;
    private final Annotation[] notes;
    Parameter(Executable of, int index, Class<?> type, Type generic, Annotation[] notes) { this.of = of; this.index = index; this.type = type; this.generic = generic; this.notes = notes; }
    public String getName() { return "arg" + index; }
    public Class<?> getType() { return type; }
    public Type getParameterizedType() { return generic; }
    public Executable getDeclaringExecutable() { return of; }
    public Annotation[] getDeclaredAnnotations() { return notes.clone(); }
    public String toString() { return generic.getTypeName() + " " + getName(); }
}
