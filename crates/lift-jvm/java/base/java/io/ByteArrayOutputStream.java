package java.io;
public class ByteArrayOutputStream extends OutputStream {
    private byte[] data = new byte[32];
    private int size;
    public ByteArrayOutputStream() {}
    public ByteArrayOutputStream(int n) {}
    private void room(int n) { if (size + n > data.length) data = java.util.Arrays.copyOf(data, Math.max(data.length * 2, size + n)); }
    public void write(int b) { room(1); data[size++] = (byte) b; }
    public void write(byte[] b, int off, int len) { room(len); System.arraycopy(b, off, data, size, len); size += len; }
    public byte[] toByteArray() { return java.util.Arrays.copyOf(data, size); }
    public int size() { return size; }
    public void reset() { size = 0; }
    public String toString() { return new String(data, 0, size); }
    public void writeTo(OutputStream o) throws IOException { o.write(data, 0, size); }
    public String toString(String charset) throws IOException { return toString(); }
}
