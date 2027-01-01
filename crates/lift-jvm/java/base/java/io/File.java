package java.io;
public class File implements Serializable, Comparable<File> {
    public static final String separator = "/", pathSeparator = ":";
    public static final char separatorChar = '/', pathSeparatorChar = ':';
    private final String path;
    public File(String p) { path = p; }
    public File(String parent, String child) { path = parent == null ? child : parent + "/" + child; }
    public File(File parent, String child) { this(parent == null ? null : parent.path, child); }
    public String getPath() { return path; }
    public String getName() { return path.substring(path.lastIndexOf('/') + 1); }
    public String getParent() { int i = path.lastIndexOf('/'); return i < 0 ? null : path.substring(0, i); }
    public File getParentFile() { String p = getParent(); return p == null ? null : new File(p); }
    public String getAbsolutePath() { return path.startsWith("/") ? path : System.getProperty("user.dir") + "/" + path; }
    public File getAbsoluteFile() { return new File(getAbsolutePath()); }
    public boolean exists() { return Host.kind(path) != 0; }
    public boolean isFile() { return Host.kind(path) == 1; }
    public boolean isDirectory() { return Host.kind(path) == 2; }
    public boolean canRead() { return exists(); }
    public boolean canWrite() { return exists(); }
    public long length() { byte[] b = Host.read(path); return b == null ? 0 : b.length; }
    public boolean delete() { return Host.delete(path); }
    public boolean mkdir() { return Host.mkdir(path); }
    public boolean mkdirs() { File p = getParentFile(); if (p != null && !p.exists()) p.mkdirs(); return mkdir(); }
    public boolean createNewFile() throws IOException {
        if (exists()) return false;
        if (!Host.write(path, new byte[0], 0, false)) throw new IOException("cannot create " + path);
        return true;
    }
    public String[] list() {
        String all = Host.list(path);
        if (all == null) return null;
        if (all.isEmpty()) return new String[0];
        String[] names = all.split("\n");
        java.util.Arrays.sort(names);
        return names;
    }
    public File[] listFiles() {
        String[] names = list();
        if (names == null) return null;
        File[] out = new File[names.length];
        for (int i = 0; i < names.length; i++) out[i] = new File(this, names[i]);
        return out;
    }
    static byte[] contents(String path) throws FileNotFoundException {
        byte[] b = Host.read(path);
        if (b == null) throw new FileNotFoundException(path + " (No such file or directory)");
        return b;
    }
    public java.nio.file.Path toPath() { return java.nio.file.Path.of(path); }
    public String toString() { return path; }
    public boolean equals(Object o) { return o instanceof File && ((File) o).path.equals(path); }
    public int hashCode() { return path.hashCode(); }
    public int compareTo(File o) { return path.compareTo(o.path); }
    public File[] listFiles(FilenameFilter f) {
        File[] all = listFiles();
        if (all == null || f == null) return all;
        java.util.ArrayList<File> out = new java.util.ArrayList<>();
        for (File one : all) if (f.accept(this, one.getName())) out.add(one);
        return out.toArray(new File[0]);
    }
    /* A copy and then the removal of the old one, which does not do for folders with files. */
    public boolean renameTo(File to) {
        if (isDirectory()) {
            if (!to.exists() && !to.mkdir()) return false;
            for (File one : listFiles()) if (!one.renameTo(new File(to, one.getName()))) return false;
            return delete();
        }
        byte[] b = Host.read(path);
        return b != null && Host.write(to.path, b, b.length, false) && (to.path.equals(path) || delete());
    }
    public File[] listFiles(FileFilter f) {
        File[] all = listFiles();
        if (all == null || f == null) return all;
        java.util.ArrayList<File> out = new java.util.ArrayList<>();
        for (File one : all) if (f.accept(one)) out.add(one);
        return out.toArray(new File[0]);
    }
}
