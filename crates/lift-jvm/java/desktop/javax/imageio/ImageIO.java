package javax.imageio;
import java.awt.image.BufferedImage;
import java.awt.image.RenderedImage;
import java.io.*;
import java.net.URL;
public final class ImageIO {
    public static BufferedImage read(InputStream in) throws IOException {
        if (in == null) throw new IllegalArgumentException("input == null!");
        return BufferedImage.decoded(in.readAllBytes());
    }
    public static BufferedImage read(File f) throws IOException {
        if (!f.isFile()) throw new IOException("Can't read input file!");
        return read(new FileInputStream(f));
    }
    public static BufferedImage read(URL u) throws IOException {
        if (u == null) throw new IllegalArgumentException("input == null!");
        return read(u.openStream());
    }
    /** Writes PNG only, without compression. */
    public static boolean write(RenderedImage b, String format, OutputStream out) throws IOException {
        if (!format.equalsIgnoreCase("png")) return false;
        int w = b.getWidth(), h = b.getHeight();
        byte[] raw = new byte[(w * 4 + 1) * h];
        int at = 0;
        for (int y = 0; y < h; y++) {
            at++;
            for (int x = 0; x < w; x++) {
                int p = b.getRGB(x, y);
                raw[at++] = (byte) (p >> 16);
                raw[at++] = (byte) (p >> 8);
                raw[at++] = (byte) p;
                raw[at++] = (byte) (b.hasAlpha() ? p >> 24 : 255);
            }
        }
        ByteArrayOutputStream zip = new ByteArrayOutputStream();
        zip.write(0x78);
        zip.write(1);
        for (int from = 0; from < raw.length; from += 65535) {
            int n = Math.min(65535, raw.length - from);
            zip.write(from + n == raw.length ? 1 : 0);
            zip.write(n); zip.write(n >> 8); zip.write(~n); zip.write(~n >> 8);
            zip.write(raw, from, n);
        }
        int one = 1, two = 0;
        for (byte v : raw) { one = (one + (v & 255)) % 65521; two = (two + one) % 65521; }
        int sum = two << 16 | one;
        for (int s = 24; s >= 0; s -= 8) zip.write(sum >>> s);
        DataOutputStream o = new DataOutputStream(out);
        o.write(new byte[] {(byte) 137, 80, 78, 71, 13, 10, 26, 10});
        ByteArrayOutputStream head = new ByteArrayOutputStream();
        DataOutputStream d = new DataOutputStream(head);
        d.writeInt(w);
        d.writeInt(h);
        d.write(new byte[] {8, 6, 0, 0, 0});
        chunk(o, "IHDR", head.toByteArray());
        chunk(o, "IDAT", zip.toByteArray());
        chunk(o, "IEND", new byte[0]);
        o.flush();
        return true;
    }
    public static boolean write(RenderedImage b, String format, File f) throws IOException {
        try (FileOutputStream out = new FileOutputStream(f)) { return write(b, format, out); }
    }
    private static void chunk(DataOutputStream o, String name, byte[] data) throws IOException {
        o.writeInt(data.length);
        byte[] all = new byte[data.length + 4];
        System.arraycopy(name.getBytes(), 0, all, 0, 4);
        System.arraycopy(data, 0, all, 4, data.length);
        o.write(all);
        int c = -1;
        for (byte v : all) {
            c ^= v & 255;
            for (int k = 0; k < 8; k++) c = c >>> 1 ^ (0xedb88320 & -(c & 1));
        }
        o.writeInt(~c);
    }
}
