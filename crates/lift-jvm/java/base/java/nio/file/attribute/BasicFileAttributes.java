package java.nio.file.attribute;
public interface BasicFileAttributes {
    boolean isDirectory();
    boolean isRegularFile();
    boolean isSymbolicLink();
    boolean isOther();
    long size();
    Object fileKey();
    FileTime lastModifiedTime();
    FileTime lastAccessTime();
    FileTime creationTime();
}
