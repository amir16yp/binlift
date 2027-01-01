package java.lang.reflect;
/** The lifter writes a class for each interface; several are put together as the program runs. */
public class Proxy implements java.io.Serializable {
    protected InvocationHandler h;
    private static native Object make(Class<?>[] interfaces);
    public static Object newProxyInstance(ClassLoader loader, Class<?>[] interfaces, InvocationHandler h) {
        java.util.Objects.requireNonNull(h);
        for (Class<?> i : interfaces) if (!i.isInterface()) throw new IllegalArgumentException(i.getName() + " is not an interface");
        Proxy p = (Proxy) make(interfaces);
        if (p == null) throw new IllegalArgumentException("no proxy was made ready for one of these interfaces");
        p.h = h;
        return p;
    }
    public static boolean isProxyClass(Class<?> c) { return c.getSuperclass() == Proxy.class; }
    public static InvocationHandler getInvocationHandler(Object proxy) {
        if (!(proxy instanceof Proxy)) throw new IllegalArgumentException("not a proxy instance");
        return ((Proxy) proxy).h;
    }
    static Object call(Proxy p, Class<?> from, String name, String desc, Object[] args) {
        try {
            for (Method m : from.getDeclaredMethods())
                if (m.getName().equals(name) && m.signature().equals(name + desc)) return p.h.invoke(p, m, args.length == 0 ? null : args);
            throw new InternalError(name);
        } catch (Throwable t) { throw Proxy.<RuntimeException>pass(t); }
    }
    /* Whatever is thrown goes on as it is, checked or not. */
    @SuppressWarnings("unchecked") private static <T extends Throwable> T pass(Throwable t) throws T { throw (T) t; }
}
