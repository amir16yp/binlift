package java.nio.file;
import java.io.IOException;
import java.nio.file.attribute.BasicFileAttributes;
public class SimpleFileVisitor<T> implements FileVisitor<T> {
    protected SimpleFileVisitor() {}
    public FileVisitResult preVisitDirectory(T dir, BasicFileAttributes attrs) throws IOException { return FileVisitResult.CONTINUE; }
    public FileVisitResult visitFile(T file, BasicFileAttributes attrs) throws IOException { return FileVisitResult.CONTINUE; }
    public FileVisitResult visitFileFailed(T file, IOException e) throws IOException { throw e; }
    public FileVisitResult postVisitDirectory(T dir, IOException e) throws IOException { if (e != null) throw e; return FileVisitResult.CONTINUE; }
}
