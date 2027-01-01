package javax.sound.sampled;
public abstract class Control { public static class Type { private final String name; protected Type(String n) { name = n; } public String toString() { return name; } } }
