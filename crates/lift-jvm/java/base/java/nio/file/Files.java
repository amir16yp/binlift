package java.nio.file;
import java.io.*;
import java.util.*;
import java.nio.file.attribute.FileAttribute;
public final class Files {
    public static boolean exists(Path p, LinkOption... options) { return p.toFile().exists(); }
    public static boolean isDirectory(Path p, LinkOption... options) { return p.toFile().isDirectory(); }
    public static byte[] readAllBytes(Path p) throws IOException {
        byte[] b = new FileInputStream(p.toString()).readAllBytes();
        return b;
    }
    public static String readString(Path p) throws IOException { return new String(readAllBytes(p)); }
    public static List<String> readAllLines(Path p) throws IOException {
        ArrayList<String> out = new ArrayList<>();
        BufferedReader r = newBufferedReader(p);
        for (String l; (l = r.readLine()) != null;) out.add(l);
        return out;
    }
    public static java.util.stream.Stream<String> lines(Path p) throws IOException { return readAllLines(p).stream(); }
    public static Path write(Path p, byte[] b, OpenOption... options) throws IOException {
        try (OutputStream o = newOutputStream(p, options)) { o.write(b); }
        return p;
    }
    public static Path write(Path p, Iterable<? extends CharSequence> lines, OpenOption... options) throws IOException {
        StringBuilder b = new StringBuilder();
        for (CharSequence l : lines) b.append(l).append('\n');
        return writeString(p, b, options);
    }
    public static Path writeString(Path p, CharSequence s, OpenOption... options) throws IOException { return write(p, s.toString().getBytes(), options); }
    public static BufferedReader newBufferedReader(Path p) throws IOException { return new BufferedReader(new FileReader(p.toString())); }
    public static BufferedWriter newBufferedWriter(Path p, OpenOption... options) throws IOException { return new BufferedWriter(new OutputStreamWriter(newOutputStream(p, options))); }
    public static InputStream newInputStream(Path p, OpenOption... options) throws IOException { return new FileInputStream(p.toString()); }
    public static OutputStream newOutputStream(Path p, OpenOption... options) throws IOException {
        boolean append = false;
        for (OpenOption o : options) if (o == StandardOpenOption.APPEND) append = true;
        return new FileOutputStream(p.toString(), append);
    }
    public static Path createFile(Path p, FileAttribute<?>... attributes) throws IOException { if (!p.toFile().createNewFile()) throw new IOException("the file exists: " + p); return p; }
    public static Path createDirectory(Path p, FileAttribute<?>... attributes) throws IOException { if (!p.toFile().mkdir()) throw new IOException("cannot create " + p); return p; }
    public static Path createDirectories(Path p, FileAttribute<?>... attributes) throws IOException { p.toFile().mkdirs(); return p; }
    public static void delete(Path p) throws IOException { if (!p.toFile().delete()) throw new IOException("cannot delete " + p); }
    public static boolean deleteIfExists(Path p) { return p.toFile().delete(); }
    public static long size(Path p) throws IOException { return readAllBytes(p).length; }
    public static Path copy(Path from, Path to, CopyOption... options) throws IOException {
        boolean replace = false;
        for (CopyOption o : options) if (o == StandardCopyOption.REPLACE_EXISTING) replace = true;
        if (!replace && exists(to)) throw new IOException("the file exists: " + to);
        if (isDirectory(from)) to.toFile().mkdir();
        else write(to, readAllBytes(from));
        return to;
    }
    public static DirectoryStream<Path> newDirectoryStream(Path p) throws IOException {
        String[] names = p.toFile().list();
        if (names == null) throw new IOException("not a folder: " + p);
        ArrayList<Path> out = new ArrayList<>();
        for (String n : names) out.add(p.resolve(n));
        return new DirectoryStream<Path>() {
            public Iterator<Path> iterator() { return out.iterator(); }
            public void close() {}
        };
    }
    public static Path walkFileTree(Path from, FileVisitor<? super Path> visitor) throws IOException {
        walk(from, visitor);
        return from;
    }
    private static FileVisitResult walk(Path p, FileVisitor<? super Path> v) throws IOException {
        java.nio.file.attribute.BasicFileAttributes a = new Attributes(p.toFile());
        if (!p.toFile().exists()) return v.visitFileFailed(p, new IOException("no such file: " + p));
        if (!p.toFile().isDirectory()) return v.visitFile(p, a);
        FileVisitResult r = v.preVisitDirectory(p, a);
        if (r != FileVisitResult.CONTINUE) return r == FileVisitResult.SKIP_SUBTREE ? FileVisitResult.CONTINUE : r;
        for (String n : p.toFile().list()) {
            r = walk(p.resolve(n), v);
            if (r == FileVisitResult.TERMINATE) return r;
            if (r == FileVisitResult.SKIP_SIBLINGS) break;
        }
        return v.postVisitDirectory(p, null);
    }
    private static final class Attributes implements java.nio.file.attribute.BasicFileAttributes {
        private final java.io.File f;
        Attributes(java.io.File f) { this.f = f; }
        public boolean isDirectory() { return f.isDirectory(); }
        public boolean isRegularFile() { return f.isFile(); }
        public boolean isSymbolicLink() { return false; }
        public boolean isOther() { return false; }
        public long size() { return f.length(); }
        public Object fileKey() { return null; }
        public java.nio.file.attribute.FileTime lastModifiedTime() { return null; }
        public java.nio.file.attribute.FileTime lastAccessTime() { return null; }
        public java.nio.file.attribute.FileTime creationTime() { return null; }
    }
}
