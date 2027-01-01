package javax.swing;
import java.awt.*;
import java.awt.event.*;
public class JComboBox<E> extends JComponent {
    private final java.util.ArrayList<E> items = new java.util.ArrayList<>();
    private int chosen = -1;
    private final java.util.ArrayList<ActionListener> actions = new java.util.ArrayList<>();
    public JComboBox() {}
    public JComboBox(E[] all) { for (E e : all) addItem(e); }
    public void addItem(E e) { items.add(e); if (chosen < 0) chosen = 0; repaint(); }
    public void removeAllItems() { items.clear(); chosen = -1; repaint(); }
    public int getItemCount() { return items.size(); }
    public E getItemAt(int i) { return i >= 0 && i < items.size() ? items.get(i) : null; }
    public Object getSelectedItem() { return getItemAt(chosen); }
    public int getSelectedIndex() { return chosen; }
    public void setSelectedIndex(int i) {
        chosen = i;
        for (ActionListener l : actions) l.actionPerformed(new ActionEvent(this, 1001, "comboBoxChanged"));
        repaint();
    }
    public void setSelectedItem(Object o) { int i = items.indexOf(o); if (i >= 0) setSelectedIndex(i); }
    public void addActionListener(ActionListener l) { actions.add(l); }
    public Dimension getPreferredSize() {
        if (isPreferredSizeSet()) return super.getPreferredSize();
        int w = 40;
        for (E e : items) w = Math.max(w, widthOf(String.valueOf(e)));
        return new Dimension(w + 34, 26);
    }
    protected void clicked() {
        JPopupMenu list = new JPopupMenu();
        for (int i = 0; i < items.size(); i++) {
            int n = i;
            JMenuItem item = new JMenuItem(String.valueOf(items.get(i)));
            item.addActionListener(e -> setSelectedIndex(n));
            list.add(item);
        }
        list.show(this, 0, getHeight());
    }
    protected void paintComponent(Graphics g) {
        g.setColor(Color.white);
        g.fillRoundRect(1, 1, getWidth() - 2, getHeight() - 2, 8, 8);
        g.setColor(Color.gray);
        g.drawRoundRect(1, 1, getWidth() - 3, getHeight() - 3, 8, 8);
        int x = getWidth() - 15, y = getHeight() / 2 - 2;
        g.fillPolygon(new int[] {x, x + 8, x + 4}, new int[] {y, y, y + 5}, 3);
        g.setColor(Color.black);
        if (chosen >= 0) g.drawString(String.valueOf(items.get(chosen)), 8, getHeight() / 2 + 4);
    }
}
