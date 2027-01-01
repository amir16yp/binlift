package java.awt.image;
public final class DataBufferInt extends DataBuffer {
    private final int[] data;
    public DataBufferInt(int[] d) { data = d; }
    public int[] getData() { return data; }
    public int getSize() { return data.length; }
    public int getElem(int i) { return data[i]; }
    public void setElem(int i, int v) { data[i] = v; }
}
