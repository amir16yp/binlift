package java.util.regex;
/** A part of a pattern: it matches at a place and goes on to what follows. */
abstract class Node {
    Node next;
    abstract boolean match(Matcher m, int at);

    static final class End extends Node {
        boolean match(Matcher m, int at) {
            if (m.whole && at != m.to) return false;
            m.groups[1] = at;
            return true;
        }
    }
    static final class Set extends Node {
        private final StringBuilder ranges = new StringBuilder();
        private final java.util.ArrayList<Set> also = new java.util.ArrayList<>();
        boolean negated, fold;
        void add(char a, char b) { ranges.append(a).append(b); }
        void add(Set s) { also.add(s); }
        private boolean within(char c) {
            for (int i = 0; i < ranges.length(); i += 2) if (c >= ranges.charAt(i) && c <= ranges.charAt(i + 1)) return true;
            for (Set s : also) if (s.has(c)) return true;
            return false;
        }
        boolean has(char c) {
            boolean in = within(c) || fold && (within(Character.toLowerCase(c)) || within(Character.toUpperCase(c)));
            return in != negated;
        }
        boolean match(Matcher m, int at) { return at < m.to && has(m.text.charAt(at)) && next.match(m, at + 1); }
    }
    /** One character repeated: by counting, so that long runs do not nest calls. */
    static final class Run extends Node {
        final Set of;
        final int min, max;
        final boolean lazy;
        Run(Set of, int min, int max, boolean lazy) { this.of = of; this.min = min; this.max = max; this.lazy = lazy; }
        boolean match(Matcher m, int at) {
            int n = 0;
            while (n < min) { if (at + n >= m.to || !of.has(m.text.charAt(at + n))) return false; n++; }
            if (lazy) {
                while (true) {
                    if (next.match(m, at + n)) return true;
                    if (n >= max || at + n >= m.to || !of.has(m.text.charAt(at + n))) return false;
                    n++;
                }
            }
            while (n < max && at + n < m.to && of.has(m.text.charAt(at + n))) n++;
            for (; n >= min; n--) if (next.match(m, at + n)) return true;
            return false;
        }
    }
    static final class Either extends Node {
        final java.util.ArrayList<Node> ways = new java.util.ArrayList<>();
        boolean match(Matcher m, int at) { for (Node w : ways) if (w.match(m, at)) return true; return false; }
    }
    static final class Open extends Node {
        final int group;
        Open(int g) { group = g; }
        boolean match(Matcher m, int at) {
            int old = m.starts[group];
            m.starts[group] = at;
            if (next.match(m, at)) return true;
            m.starts[group] = old;
            return false;
        }
    }
    static final class Close extends Node {
        final int group;
        Close(int g) { group = g; }
        boolean match(Matcher m, int at) {
            int a = m.groups[group * 2], b = m.groups[group * 2 + 1];
            m.groups[group * 2] = m.starts[group];
            m.groups[group * 2 + 1] = at;
            if (next.match(m, at)) return true;
            m.groups[group * 2] = a;
            m.groups[group * 2 + 1] = b;
            return false;
        }
    }
    static final class Again extends Node {
        final int group;
        Again(int g) { group = g; }
        boolean match(Matcher m, int at) {
            int a = m.groups[group * 2], b = m.groups[group * 2 + 1];
            if (a < 0 || at + b - a > m.to) return false;
            for (int i = 0; i < b - a; i++) if (m.text.charAt(a + i) != m.text.charAt(at + i)) return false;
            return next.match(m, at + b - a);
        }
    }
    /** A group repeated. */
    static final class Loop extends Node {
        Node body;
        final int min, max, slot;
        final boolean lazy;
        Loop(int min, int max, boolean lazy, int slot) { this.min = min; this.max = max; this.lazy = lazy; this.slot = slot; }
        boolean match(Matcher m, int at) {
            int count = m.counts[slot], last = m.places[slot];
            m.counts[slot] = 0;
            m.places[slot] = -1;
            boolean ok = turn(m, at);
            m.counts[slot] = count;
            m.places[slot] = last;
            return ok;
        }
        boolean turn(Matcher m, int at) {
            int count = m.counts[slot], last = m.places[slot];
            if (count >= min && (count >= max || at == last)) return next.match(m, at);
            if (count >= min && lazy && next.match(m, at)) return true;
            m.counts[slot] = count + 1;
            m.places[slot] = at;
            if (body.match(m, at)) return true;
            m.counts[slot] = count;
            m.places[slot] = last;
            return count >= min && !lazy && next.match(m, at);
        }
    }
    static final class Back extends Node {
        final Loop loop;
        Back(Loop l) { loop = l; }
        boolean match(Matcher m, int at) { return loop.turn(m, at); }
    }
    static final class Anchor extends Node {
        final char kind;
        Anchor(char k) { kind = k; }
        private static boolean word(Matcher m, int i) { return i >= 0 && i < m.to && (Character.isLetterOrDigit(m.text.charAt(i)) || m.text.charAt(i) == '_'); }
        boolean match(Matcher m, int at) {
            boolean ok = kind == '^' ? at == 0 || m.lines && m.text.charAt(at - 1) == '\n'
                : kind == '$' ? at == m.to || m.lines && m.text.charAt(at) == '\n'
                : (word(m, at - 1) != word(m, at)) == (kind == 'b');
            return ok && next.match(m, at);
        }
    }
    static final class Look extends Node {
        Node body;
        final boolean negated;
        Look(boolean n) { negated = n; }
        boolean match(Matcher m, int at) {
            boolean whole = m.whole;
            int end = m.groups[1];
            m.whole = false;
            boolean found = body.match(m, at);
            m.whole = whole;
            m.groups[1] = end;
            return found != negated && next.match(m, at);
        }
    }
    static final class Empty extends Node { boolean match(Matcher m, int at) { return next.match(m, at); } }
}
