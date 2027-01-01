package java.io;
final class Host {
    static native int kind(String path);
    static native byte[] read(String path);
    static native boolean write(String path, byte[] data, int length, boolean append);
    static native boolean delete(String path);
    static native boolean mkdir(String path);
    static native String list(String path);
    static native int stdin(byte[] into, int off, int len);
}
