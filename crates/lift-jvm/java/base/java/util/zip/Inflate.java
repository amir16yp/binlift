package java.util.zip;
/** RFC 1951, over bytes that are all there. */
final class Inflate {
    private final byte[] in;
    int at;
    private int bits, count;
    private byte[] out = new byte[256];
    private int length;
    Inflate(byte[] in, int at) { this.in = in; this.at = at; }

    private int take(int n) throws ZipException {
        while (count < n) {
            if (at >= in.length) throw new ZipException("compressed data ends early");
            bits |= (in[at++] & 255) << count;
            count += 8;
        }
        int v = bits & (1 << n) - 1;
        bits >>>= n;
        count -= n;
        return v;
    }
    /* How many codes there are of each length, and the symbols in code order. */
    private static int[][] table(int[] lengths) {
        int[] counts = new int[16], from = new int[16], symbols = new int[lengths.length];
        for (int l : lengths) counts[l]++;
        counts[0] = 0;
        for (int i = 1; i < 16; i++) from[i] = from[i - 1] + counts[i - 1];
        for (int s = 0; s < lengths.length; s++) if (lengths[s] > 0) symbols[from[lengths[s]]++] = s;
        return new int[][] {counts, symbols};
    }
    private int symbol(int[][] t) throws ZipException {
        int code = 0, first = 0, index = 0;
        for (int len = 1; len < 16; len++) {
            code |= take(1);
            int n = t[0][len];
            if (code - first < n) return t[1][index + code - first];
            index += n;
            first = first + n << 1;
            code <<= 1;
        }
        throw new ZipException("bad code");
    }
    private void put(int b) {
        if (length == out.length) out = java.util.Arrays.copyOf(out, length * 2);
        out[length++] = (byte) b;
    }
    private static final int[] BASE = {3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258};
    private static final int[] EXTRA = {0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,0};
    private static final int[] FAR = {1,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577};
    private static final int[] ORDER = {16,17,18,0,8,7,9,6,10,5,11,4,12,3,13,2,14,1,15};

    byte[] run() throws ZipException {
        int last;
        do {
            last = take(1);
            int kind = take(2);
            if (kind == 0) {
                bits = count = 0;
                int n = in[at] & 255 | (in[at + 1] & 255) << 8;
                at += 4;
                for (int i = 0; i < n; i++) put(in[at++]);
                continue;
            }
            int[] lit, dist;
            if (kind == 1) {
                lit = new int[288];
                for (int i = 0; i < 288; i++) lit[i] = i < 144 ? 8 : i < 256 ? 9 : i < 280 ? 7 : 8;
                dist = new int[30];
                java.util.Arrays.fill(dist, 5);
            } else if (kind == 2) {
                int nl = take(5) + 257, nd = take(5) + 1, nc = take(4) + 4;
                int[] of = new int[19];
                for (int i = 0; i < nc; i++) of[ORDER[i]] = take(3);
                int[][] codes = table(of);
                int[] all = new int[nl + nd];
                for (int i = 0; i < all.length;) {
                    int s = symbol(codes);
                    if (s < 16) { all[i++] = s; continue; }
                    int v = s == 16 ? all[i - 1] : 0;
                    int n = s == 16 ? 3 + take(2) : s == 17 ? 3 + take(3) : 11 + take(7);
                    while (n-- > 0) all[i++] = v;
                }
                lit = java.util.Arrays.copyOfRange(all, 0, nl);
                dist = java.util.Arrays.copyOfRange(all, nl, nl + nd);
            } else throw new ZipException("bad block");
            int[][] l = table(lit), d = table(dist);
            for (int s; (s = symbol(l)) != 256;) {
                if (s < 256) { put(s); continue; }
                int n = BASE[s - 257] + take(EXTRA[s - 257]);
                int far = symbol(d);
                int back = FAR[far] + take(far < 4 ? 0 : far / 2 - 1);
                while (n-- > 0) put(out[length - back]);
            }
        } while (last == 0);
        bits = count = 0;
        return java.util.Arrays.copyOf(out, length);
    }
}
