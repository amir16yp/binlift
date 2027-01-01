package java.util.regex;
/** Backtracking, without possessive or atomic groups. */
public final class Pattern {
    public static final int CASE_INSENSITIVE = 2, MULTILINE = 8, LITERAL = 16, DOTALL = 32;
    private final String source;
    final int flags;
    final Node first;
    int groups = 1, loops;
    private int at;

    private Pattern(String s, int flags) {
        source = s;
        this.flags = flags;
        Node end = new Node.End();
        if ((flags & LITERAL) != 0) {
            Node next = end;
            for (int i = s.length() - 1; i >= 0; i--) { Node.Set c = one(s.charAt(i)); c.next = next; next = c; }
            first = next;
            return;
        }
        first = alternatives(end);
        if (at < source.length()) throw new PatternSyntaxException("unmatched ) in " + source);
    }
    public static Pattern compile(String s) { return new Pattern(s, 0); }
    public static Pattern compile(String s, int flags) { return new Pattern(s, flags); }
    public Matcher matcher(CharSequence text) { return new Matcher(this, text.toString()); }
    public static boolean matches(String regex, CharSequence text) { return compile(regex).matcher(text).matches(); }
    public static String quote(String s) { return "\\Q" + s + "\\E"; }
    public String pattern() { return source; }
    public String toString() { return source; }
    public String[] split(CharSequence input) { return split(input, 0); }
    public String[] split(CharSequence input, int limit) {
        java.util.ArrayList<String> parts = new java.util.ArrayList<>();
        String s = input.toString();
        Matcher m = matcher(s);
        int from = 0;
        while ((limit <= 0 || parts.size() < limit - 1) && m.find()) {
            if (m.end() == 0) continue;
            parts.add(s.substring(from, m.start()));
            from = m.end();
        }
        parts.add(s.substring(from));
        int n = parts.size();
        if (limit == 0 && from > 0) while (n > 0 && parts.get(n - 1).isEmpty()) n--;
        String[] out = new String[n];
        for (int i = 0; i < n; i++) out[i] = parts.get(i);
        return out;
    }

    private Node.Set one(char c) {
        Node.Set s = new Node.Set();
        s.add(c, c);
        s.fold = (flags & CASE_INSENSITIVE) != 0;
        return s;
    }
    private Node alternatives(Node after) {
        Node.Either either = new Node.Either();
        either.ways.add(sequence(after));
        while (at < source.length() && source.charAt(at) == '|') { at++; either.ways.add(sequence(after)); }
        return either.ways.size() == 1 ? either.ways.get(0) : either;
    }
    /* A piece: where it starts, and what must be pointed at what follows. */
    private static final class Piece {
        Node head;
        Node[] tails;
        Node.Set single;
        Piece(Node head, Node tail) { this.head = head; tails = new Node[] {tail}; }
        void then(Node n) { for (Node t : tails) t.next = n; }
    }
    private Node sequence(Node after) {
        java.util.ArrayList<Piece> pieces = new java.util.ArrayList<>();
        while (at < source.length() && source.charAt(at) != '|' && source.charAt(at) != ')') {
            if (source.startsWith("\\Q", at)) {
                int end = source.indexOf("\\E", at);
                if (end < 0) end = source.length();
                for (int i = at + 2; i < end; i++) { Node.Set c = one(source.charAt(i)); pieces.add(new Piece(c, c)); }
                at = Math.min(end + 2, source.length());
                continue;
            }
            Piece p = atom();
            if (p != null) pieces.add(repeated(p));
        }
        Node next = after;
        for (int i = pieces.size() - 1; i >= 0; i--) { pieces.get(i).then(next); next = pieces.get(i).head; }
        return next;
    }
    private int number() {
        int n = 0;
        while (Character.isDigit(source.charAt(at))) n = n * 10 + source.charAt(at++) - '0';
        return n;
    }
    private Piece repeated(Piece p) {
        if (at >= source.length()) return p;
        int min, max = 0x7fffffff;
        char c = source.charAt(at);
        if (c == '*') min = 0;
        else if (c == '+') min = 1;
        else if (c == '?') { min = 0; max = 1; }
        else if (c == '{') {
            at++;
            min = max = number();
            if (source.charAt(at) == ',') { at++; max = source.charAt(at) == '}' ? 0x7fffffff : number(); }
        } else return p;
        at++;
        boolean lazy = at < source.length() && source.charAt(at) == '?';
        if (lazy || at < source.length() && source.charAt(at) == '+') at++;
        if (p.single != null) { Node r = new Node.Run(p.single, min, max, lazy); return repeated(new Piece(r, r)); }
        Node.Loop loop = new Node.Loop(min, max, lazy, loops++);
        p.then(new Node.Back(loop));
        loop.body = p.head;
        return repeated(new Piece(loop, loop));
    }
    private Piece single(Node.Set s) { Piece p = new Piece(s, s); p.single = s; return p; }
    private Piece atom() {
        char c = source.charAt(at++);
        if (c == '.') {
            Node.Set s = new Node.Set();
            if ((flags & DOTALL) == 0) { s.add('\n', '\n'); s.add('\r', '\r'); }
            s.negated = true;
            return single(s);
        }
        if (c == '^' || c == '$') { Node a = new Node.Anchor(c); return new Piece(a, a); }
        if (c == '[') return single(set());
        if (c == '(') return group();
        if (c == '*' || c == '+' || c == '?') throw new PatternSyntaxException("nothing to repeat in " + source);
        if (c != '\\') return single(one(c));
        char e = source.charAt(at++);
        if (e == 'b' || e == 'B') { Node a = new Node.Anchor(e); return new Piece(a, a); }
        if (e >= '1' && e <= '9') { Node a = new Node.Again(e - '0'); return new Piece(a, a); }
        return single(escape(e));
    }
    /* The classes of ASCII that POSIX names, and the letters and digits of Unicode's. */
    private void named(Node.Set s) {
        String name;
        if (source.charAt(at) == '{') {
            int end = source.indexOf('}', at);
            name = source.substring(at + 1, end);
            at = end + 1;
        } else name = String.valueOf(source.charAt(at++));
        switch (name) {
            case "Print": s.add(' ', '~'); break;
            case "Graph": s.add('!', '~'); break;
            case "ASCII": s.add((char) 0, (char) 127); break;
            case "Lower": s.add('a', 'z'); break;
            case "Upper": s.add('A', 'Z'); break;
            case "Alpha": s.add('a', 'z'); s.add('A', 'Z'); break;
            case "Digit": s.add('0', '9'); break;
            case "Alnum": s.add('a', 'z'); s.add('A', 'Z'); s.add('0', '9'); break;
            case "L": case "IsAlphabetic": case "IsLetter": s.add('a', 'z'); s.add('A', 'Z'); s.add((char) 0xc0, (char) 0xd6); s.add((char) 0xd8, (char) 0xf6); s.add((char) 0xf8, (char) 0x24f); s.add((char) 0x370, (char) 0x52f); break;
            case "Punct": s.add('!', '/'); s.add(':', '@'); s.add('[', '`'); s.add('{', '~'); break;
            case "Space": s.add(' ', ' '); s.add('\t', '\r'); break;
            case "Blank": s.add(' ', ' '); s.add('\t', '\t'); break;
            case "Cntrl": s.add((char) 0, (char) 31); s.add((char) 127, (char) 127); break;
            case "XDigit": s.add('0', '9'); s.add('a', 'f'); s.add('A', 'F'); break;
            default: throw new PatternSyntaxException("unsupported character class " + name);
        }
    }
    private Node.Set escape(char e) {
        Node.Set s = new Node.Set();
        char low = Character.toLowerCase(e);
        if (low == 'p') { named(s); s.negated = e == 'P'; return s; }
        if (low == 'd') s.add('0', '9');
        else if (low == 'w') { s.add('a', 'z'); s.add('A', 'Z'); s.add('0', '9'); s.add('_', '_'); }
        else if (low == 's') { s.add(' ', ' '); s.add('\t', '\r'); }
        else return one(e == 'n' ? '\n' : e == 't' ? '\t' : e == 'r' ? '\r' : e == 'f' ? '\f' : e);
        s.negated = e != low;
        return s;
    }
    private Node.Set set() {
        Node.Set s = new Node.Set();
        s.fold = (flags & CASE_INSENSITIVE) != 0;
        if (source.charAt(at) == '^') { s.negated = true; at++; }
        boolean first = true;
        while (source.charAt(at) != ']' || first) {
            first = false;
            char c = source.charAt(at++);
            if (c == '[') { s.add(set()); continue; }
            if (c == '\\') {
                char e = source.charAt(at++);
                Node.Set x = escape(e);
                if ("dDwWsS".indexOf(e) >= 0) { s.add(x); continue; }
                c = e == 'n' ? '\n' : e == 't' ? '\t' : e == 'r' ? '\r' : e;
            }
            if (source.charAt(at) == '-' && source.charAt(at + 1) != ']') {
                at++;
                char to = source.charAt(at++);
                if (to == '\\') to = source.charAt(at++);
                s.add(c, to);
            } else s.add(c, c);
        }
        at++;
        return s;
    }
    private Piece group() {
        int number = -1;
        Node.Look look = null;
        if (source.startsWith("?:", at)) at += 2;
        else if (source.startsWith("?=", at) || source.startsWith("?!", at)) { look = new Node.Look(source.charAt(at + 1) == '!'); at += 2; }
        else if (source.startsWith("?", at)) throw new PatternSyntaxException("a group that is not supported in " + source);
        else number = groups++;
        Node.Empty end = new Node.Empty();
        Node inner = alternatives(look != null ? new Node.End() : end);
        if (at >= source.length()) throw new PatternSyntaxException("unmatched ( in " + source);
        at++;
        if (look != null) { look.body = inner; return new Piece(look, look); }
        if (number < 0) return new Piece(inner, end);
        Node open = new Node.Open(number), close = new Node.Close(number);
        open.next = inner;
        end.next = close;
        return new Piece(open, close);
    }
}
