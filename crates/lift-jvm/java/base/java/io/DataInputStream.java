package java.io;
public class DataInputStream extends FilterInputStream {
    public DataInputStream(InputStream in) { super(in); }
    private long read(int n) throws IOException {
        long v = 0;
        for (int i = 0; i < n; i++) { int c = in.read(); if (c < 0) throw new EOFException(); v = v << 8 | c; }
        return v;
    }
    public boolean readBoolean() throws IOException { return read(1) != 0; }
    public byte readByte() throws IOException { return (byte) read(1); }
    public short readShort() throws IOException { return (short) read(2); }
    public char readChar() throws IOException { return (char) read(2); }
    public int readInt() throws IOException { return (int) read(4); }
    public long readLong() throws IOException { return read(8); }

    public int readUnsignedByte() throws IOException { return (int) read(1); }
    public int readUnsignedShort() throws IOException { return (int) read(2); }
    public float readFloat() throws IOException { return Float.intBitsToFloat(readInt()); }
    public double readDouble() throws IOException { return Double.longBitsToDouble(readLong()); }
    public void readFully(byte[] b) throws IOException { readFully(b, 0, b.length); }
    public void readFully(byte[] b, int off, int len) throws IOException { if (readNBytes(b, off, len) < len) throw new EOFException(); }
    public String readUTF() throws IOException { byte[] b = new byte[readUnsignedShort()]; readFully(b); return new String(b); }
    public int skipBytes(int n) throws IOException { return (int) skip(n); }
}
