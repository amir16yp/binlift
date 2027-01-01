package javax.sound.sampled;
public class LineEvent extends java.util.EventObject {
    public static class Type {
        public static final Type OPEN = new Type(), CLOSE = new Type(), START = new Type(), STOP = new Type();
    }
    private final Type type;
    public LineEvent(Line line, Type type) { super(line); this.type = type; }
    public Type getType() { return type; }
    public Line getLine() { return (Line) getSource(); }
}
