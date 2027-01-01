package java.io;
public class DataOutputStream extends FilterOutputStream {
    private int written;
    public DataOutputStream(OutputStream o) { super(o); }
    private void put(long v, int n) throws IOException { for (int i = n - 1; i >= 0; i--) out.write((int) (v >>> (i * 8)) & 255); written += n; }
    public void write(int b) throws IOException { out.write(b); written++; }
    public void write(byte[] b, int off, int len) throws IOException { out.write(b, off, len); written += len; }
    public void writeBoolean(boolean v) throws IOException { put(v ? 1 : 0, 1); }
    public void writeByte(int v) throws IOException { put(v, 1); }
    public void writeShort(int v) throws IOException { put(v, 2); }
    public void writeChar(int v) throws IOException { put(v, 2); }
    public void writeInt(int v) throws IOException { put(v, 4); }
    public void writeLong(long v) throws IOException { put(v, 8); }
    public void writeFloat(float v) throws IOException { writeInt(Float.floatToIntBits(v)); }
    public void writeDouble(double v) throws IOException { writeLong(Double.doubleToLongBits(v)); }
    public void writeUTF(String s) throws IOException { byte[] b = s.getBytes(); writeShort(b.length); write(b, 0, b.length); }
    public void writeBytes(String s) throws IOException { for (int i = 0; i < s.length(); i++) writeByte(s.charAt(i)); }
    public void writeChars(String s) throws IOException { for (int i = 0; i < s.length(); i++) writeChar(s.charAt(i)); }
    public int size() { return written; }
}
