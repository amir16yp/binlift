package java.lang.reflect;
import java.lang.annotation.Annotation;
public interface AnnotatedElement {
    Annotation[] getDeclaredAnnotations();
    default Annotation[] getAnnotations() { return getDeclaredAnnotations(); }
    @SuppressWarnings("unchecked") default <T extends Annotation> T getAnnotation(Class<T> type) {
        for (Annotation a : getAnnotations()) if (a.annotationType() == type) return (T) a;
        return null;
    }
    default <T extends Annotation> T getDeclaredAnnotation(Class<T> type) { return getAnnotation(type); }
    default boolean isAnnotationPresent(Class<? extends Annotation> type) { return getAnnotation(type) != null; }
    /** With those that a container annotation holds several of. */
    @SuppressWarnings("unchecked") default <T extends Annotation> T[] getAnnotationsByType(Class<T> type) {
        java.util.ArrayList<Object> found = new java.util.ArrayList<>();
        java.lang.annotation.Repeatable repeats = type.getDeclaredAnnotation(java.lang.annotation.Repeatable.class);
        for (Annotation a : getAnnotations()) {
            if (a.annotationType() == type) found.add(a);
            else if (repeats != null && a.annotationType() == repeats.value())
                try { for (Object one : (Object[]) a.annotationType().getMethod("value").invoke(a)) found.add(one); }
                catch (Exception e) { throw new RuntimeException(e); }
        }
        T[] out = (T[]) Array.newInstance(type, found.size());
        for (int i = 0; i < out.length; i++) out[i] = (T) found.get(i);
        return out;
    }
}
