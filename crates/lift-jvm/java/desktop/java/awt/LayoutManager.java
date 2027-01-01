package java.awt;
public interface LayoutManager {
    default void arrange(Container c) {}
    default Dimension size(Container c) { return new Dimension(c.width, c.height); }
}
