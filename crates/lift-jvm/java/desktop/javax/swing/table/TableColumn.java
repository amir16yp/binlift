package javax.swing.table;
public class TableColumn {
    private int width = 75, preferred = 75, min = 15, max = Integer.MAX_VALUE;
    private final int model;
    private Object header;
    private TableCellRenderer renderer;
    public TableColumn(int model) { this.model = model; }
    public int getModelIndex() { return model; }
    public int getWidth() { return width; }
    public int getPreferredWidth() { return preferred; }
    public void setWidth(int w) { width = preferred = Math.max(min, Math.min(max, w)); }
    public void setPreferredWidth(int w) { setWidth(w); }
    public void setMinWidth(int w) { min = w; setWidth(preferred); }
    public void setMaxWidth(int w) { max = w; setWidth(preferred); }
    public Object getHeaderValue() { return header; }
    public void setHeaderValue(Object v) { header = v; }
    public TableCellRenderer getCellRenderer() { return renderer; }
    public void setCellRenderer(TableCellRenderer r) { renderer = r; }
}
