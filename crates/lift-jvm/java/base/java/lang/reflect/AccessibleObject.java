package java.lang.reflect;
/** Every member is reached, private or not. */
public class AccessibleObject implements AnnotatedElement {
    String notes = "-";
    private java.lang.annotation.Annotation[] found;
    public void setAccessible(boolean b) {}
    public boolean trySetAccessible() { return true; }
    public java.lang.annotation.Annotation[] getDeclaredAnnotations() {
        if (found == null) found = Notes.annotations(notes);
        return found.clone();
    }
}
