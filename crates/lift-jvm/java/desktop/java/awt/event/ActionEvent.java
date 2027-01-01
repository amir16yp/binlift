package java.awt.event;
public class ActionEvent extends java.util.EventObject {
    private final String command;
    public ActionEvent(Object source, int id, String command) { super(source); this.command = command; }
    public String getActionCommand() { return command; }
}
