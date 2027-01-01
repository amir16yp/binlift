package javax.swing;
public class JPasswordField extends JTextField {
    private char echo = '\u2022';
    public JPasswordField() {}
    public JPasswordField(int columns) { super(columns); }
    public JPasswordField(String t) { super(t); }
    public JPasswordField(String t, int columns) { super(t, columns); }
    public char[] getPassword() { return getText().toCharArray(); }
    public void setEchoChar(char c) { echo = c; repaint(); }
    public char getEchoChar() { return echo; }
    protected boolean secret() { return echo != 0; }
    String shown() {
        if (echo == 0) return getText();
        StringBuilder b = new StringBuilder();
        for (int i = 0; i < text.length(); i++) b.append(echo);
        return b.toString();
    }
}
