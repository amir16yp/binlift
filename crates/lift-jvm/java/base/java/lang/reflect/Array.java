package java.lang.reflect;
public final class Array {
    public static int getLength(Object a) {
        if (a instanceof Object[]) return ((Object[]) a).length;
        if (a instanceof int[]) return ((int[]) a).length;
        if (a instanceof double[]) return ((double[]) a).length;
        if (a instanceof char[]) return ((char[]) a).length;
        if (a instanceof byte[]) return ((byte[]) a).length;
        if (a instanceof long[]) return ((long[]) a).length;
        if (a instanceof float[]) return ((float[]) a).length;
        if (a instanceof short[]) return ((short[]) a).length;
        if (a instanceof boolean[]) return ((boolean[]) a).length;
        throw new IllegalArgumentException("Argument is not an array");
    }
    public static Object get(Object a, int i) {
        if (a instanceof Object[]) return ((Object[]) a)[i];
        if (a instanceof int[]) return ((int[]) a)[i];
        if (a instanceof double[]) return ((double[]) a)[i];
        if (a instanceof char[]) return ((char[]) a)[i];
        if (a instanceof byte[]) return ((byte[]) a)[i];
        if (a instanceof long[]) return ((long[]) a)[i];
        if (a instanceof float[]) return ((float[]) a)[i];
        if (a instanceof short[]) return ((short[]) a)[i];
        if (a instanceof boolean[]) return ((boolean[]) a)[i];
        throw new IllegalArgumentException("Argument is not an array");
    }
    public static void set(Object a, int i, Object v) {
        if (a instanceof Object[]) ((Object[]) a)[i] = v;
        else if (a instanceof int[]) ((int[]) a)[i] = ((Number) v).intValue();
        else if (a instanceof long[]) ((long[]) a)[i] = ((Number) v).longValue();
        else if (a instanceof double[]) ((double[]) a)[i] = ((Number) v).doubleValue();
        else if (a instanceof float[]) ((float[]) a)[i] = ((Number) v).floatValue();
        else if (a instanceof short[]) ((short[]) a)[i] = ((Number) v).shortValue();
        else if (a instanceof byte[]) ((byte[]) a)[i] = ((Number) v).byteValue();
        else if (a instanceof char[]) ((char[]) a)[i] = (Character) v;
        else if (a instanceof boolean[]) ((boolean[]) a)[i] = (Boolean) v;
        else throw new IllegalArgumentException("Argument is not an array");
    }
    public static Object newInstance(Class<?> type, int length) {
        if (length < 0) throw new NegativeArraySizeException(String.valueOf(length));
        if (type == int.class) return new int[length];
        if (type == long.class) return new long[length];
        if (type == double.class) return new double[length];
        if (type == float.class) return new float[length];
        if (type == short.class) return new short[length];
        if (type == byte.class) return new byte[length];
        if (type == char.class) return new char[length];
        if (type == boolean.class) return new boolean[length];
        Object out = make("[" + type.descriptor(), length);
        if (out == null) throw new UnsupportedOperationException("the program has no array of " + type.getName());
        return out;
    }
    private static Object make(String descriptor, int length) { return Notes.newArray(descriptor, length); }
}
