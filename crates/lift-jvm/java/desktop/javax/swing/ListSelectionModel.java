package javax.swing;
import javax.swing.event.ListSelectionListener;
public interface ListSelectionModel {
    int SINGLE_SELECTION = 0, SINGLE_INTERVAL_SELECTION = 1, MULTIPLE_INTERVAL_SELECTION = 2;
    void setSelectionMode(int mode);
    int getSelectionMode();
    void addListSelectionListener(ListSelectionListener l);
    boolean isSelectedIndex(int i);
    boolean isSelectionEmpty();
    int getMinSelectionIndex();
    int getMaxSelectionIndex();
    int getLeadSelectionIndex();
    void setSelectionInterval(int a, int b);
    void addSelectionInterval(int a, int b);
    void removeSelectionInterval(int a, int b);
    void clearSelection();
    boolean getValueIsAdjusting();
}
