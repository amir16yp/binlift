package java.lang;
final class Pool {
    private static java.util.HashMap<String, String> all;
    static String of(String s) {
        if (all == null) all = new java.util.HashMap<>();
        String known = all.putIfAbsent(s, s);
        return known != null ? known : s;
    }
}
