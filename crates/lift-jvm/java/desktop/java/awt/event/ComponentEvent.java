package java.awt.event;
public class ComponentEvent extends java.util.EventObject {
    public static final int COMPONENT_MOVED = 100, COMPONENT_RESIZED = 101, COMPONENT_SHOWN = 102, COMPONENT_HIDDEN = 103;
    public ComponentEvent(java.awt.Component source, int id) { super(source); }
    public java.awt.Component getComponent() { return (java.awt.Component) getSource(); }
}
