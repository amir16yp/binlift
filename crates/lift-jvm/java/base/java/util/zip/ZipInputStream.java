package java.util.zip;
import java.io.*;
/** Reads the whole archive first, then entry by entry. */
public class ZipInputStream extends InputStream {
    private final InputStream from;
    private byte[] all;
    private int at, read;
    private byte[] data = new byte[0];
    public ZipInputStream(InputStream in) { from = in; }
    private int le(int p, int n) {
        int v = 0;
        for (int i = n - 1; i >= 0; i--) v = v << 8 | all[p + i] & 255;
        return v;
    }
    public ZipEntry getNextEntry() throws IOException {
        if (all == null) all = from.readAllBytes();
        data = new byte[0];
        read = 0;
        if (at + 30 > all.length || le(at, 4) != 0x04034b50) return null;
        int flags = le(at + 6, 2), method = le(at + 8, 2), size = le(at + 18, 4), n = le(at + 26, 2);
        ZipEntry e = new ZipEntry(new String(all, at + 30, n));
        int start = at + 30 + n + le(at + 28, 2);
        if (method == 8) {
            Inflate inflate = new Inflate(all, start);
            data = inflate.run();
            at = inflate.at;
        } else if (method == 0) {
            data = java.util.Arrays.copyOfRange(all, start, start + size);
            at = start + size;
        } else throw new ZipException("unsupported compression method");
        /* Sizes that were not known at the start come after, with or without a mark. */
        if ((flags & 8) != 0) at += le(at, 4) == 0x08074b50 ? 16 : 12;
        e.size = data.length;
        return e;
    }
    public int read() { return read < data.length ? data[read++] & 255 : -1; }
    public int read(byte[] b, int off, int len) {
        if (read >= data.length) return len == 0 ? 0 : -1;
        int n = Math.min(len, data.length - read);
        System.arraycopy(data, read, b, off, n);
        read += n;
        return n;
    }
    public int available() { return read < data.length ? 1 : 0; }
    public void closeEntry() { read = data.length; }
    public void close() throws IOException { from.close(); }
}
