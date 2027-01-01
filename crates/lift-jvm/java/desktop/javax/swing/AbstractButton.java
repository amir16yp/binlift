package javax.swing;
import java.awt.*;
import java.awt.event.*;
import javax.swing.event.*;
public abstract class AbstractButton extends JComponent implements SwingConstants {
    String text;
    Icon icon;
    boolean selected;
    private String command;
    ButtonGroup group;
    private final java.util.ArrayList<ActionListener> actions = new java.util.ArrayList<>();
    private final java.util.ArrayList<ItemListener> items = new java.util.ArrayList<>();
    private final java.util.ArrayList<ChangeListener> changes = new java.util.ArrayList<>();
    AbstractButton(String t, Icon i) { text = t == null ? "" : t; icon = i; }
    public void setText(String t) { text = t; repaint(); }
    public String getText() { return text; }
    public void setIcon(Icon i) { icon = i; repaint(); }
    public Icon getIcon() { return icon; }
    public void setActionCommand(String c) { command = c; }
    public String getActionCommand() { return command != null ? command : text; }
    public void addActionListener(ActionListener l) { actions.add(l); }
    public void removeActionListener(ActionListener l) { actions.remove(l); }
    public void addItemListener(ItemListener l) { items.add(l); }
    public void addChangeListener(ChangeListener l) { changes.add(l); }
    public boolean isSelected() { return selected; }
    public void setSelected(boolean s) {
        if (s == selected) return;
        selected = s;
        if (s && group != null) group.chose(this);
        for (ItemListener l : items) l.itemStateChanged(new ItemEvent(this, s ? 1 : 2));
        for (ChangeListener l : changes) l.stateChanged(new ChangeEvent(this));
        repaint();
    }
    public void setContentAreaFilled(boolean b) {}
    public void setBorderPainted(boolean b) {}
    public void setFocusPainted(boolean b) {}
    public void setMargin(Insets i) {}
    public void setMnemonic(int key) {}
    public void setHorizontalAlignment(int a) {}
    void toggle() {}
    protected void clicked() { doClick(); }
    public void doClick() {
        if (!isEnabled()) return;
        toggle();
        for (ActionListener l : actions) l.actionPerformed(new ActionEvent(this, 1001, getActionCommand()));
    }
    void label(Graphics g, int x, int width) {
        g.setColor(isEnabled() ? getForeground() : Color.gray);
        FontMetrics m = g.getFontMetrics();
        int w = m.stringWidth(text) + (icon != null ? icon.getIconWidth() + (text.isEmpty() ? 0 : 4) : 0);
        int at = x + Math.max(0, (width - w) / 2);
        if (icon != null) {
            icon.paintIcon(this, g, at, (getHeight() - icon.getIconHeight()) / 2);
            at += icon.getIconWidth() + 4;
        }
        g.drawString(text, at, (getHeight() + m.getAscent() - m.getDescent()) / 2);
    }
}
