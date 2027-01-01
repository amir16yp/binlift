package javax.swing.event;
public class TableModelEvent extends java.util.EventObject {
    public static final int INSERT = 1, UPDATE = 0, DELETE = -1, ALL_COLUMNS = -1, HEADER_ROW = -1;
    private final int first, last, column, type;
    public TableModelEvent(javax.swing.table.TableModel source) { this(source, 0, Integer.MAX_VALUE, ALL_COLUMNS, UPDATE); }
    public TableModelEvent(javax.swing.table.TableModel source, int row) { this(source, row, row, ALL_COLUMNS, UPDATE); }
    public TableModelEvent(javax.swing.table.TableModel source, int first, int last, int column, int type) { super(source); this.first = first; this.last = last; this.column = column; this.type = type; }
    public int getFirstRow() { return first; }
    public int getLastRow() { return last; }
    public int getColumn() { return column; }
    public int getType() { return type; }
}
