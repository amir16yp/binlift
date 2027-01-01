package java.awt.image;
public interface ImageObserver { default boolean imageUpdate(java.awt.Image i, int a, int b, int c, int d, int e) { return false; } }
