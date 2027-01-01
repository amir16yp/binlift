package javax.swing;
import java.awt.*;
/** The system's own dialogs, which hold the program until answered. */
public class JOptionPane {
    public static final int ERROR_MESSAGE = 0, INFORMATION_MESSAGE = 1, WARNING_MESSAGE = 2, QUESTION_MESSAGE = 3, PLAIN_MESSAGE = -1;
    public static final int DEFAULT_OPTION = -1, YES_NO_OPTION = 0, YES_NO_CANCEL_OPTION = 1, OK_CANCEL_OPTION = 2;
    public static final int YES_OPTION = 0, OK_OPTION = 0, NO_OPTION = 1, CANCEL_OPTION = 2, CLOSED_OPTION = -1;
    private static native int dialog(String title, String message, String[] buttons, char[] input);
    public static void showMessageDialog(Component over, Object message) { showMessageDialog(over, message, "Message", 1); }
    public static void showMessageDialog(Component over, Object message, String title, int kind) {
        dialog(title, String.valueOf(message), new String[] {"OK"}, null);
    }
    public static void showMessageDialog(Component over, Object message, String title, int kind, Icon icon) { showMessageDialog(over, message, title, kind); }
    public static int showConfirmDialog(Component over, Object message) { return showConfirmDialog(over, message, "Select an Option", 1); }
    public static int showConfirmDialog(Component over, Object message, String title, int options) {
        String[] buttons = options == YES_NO_OPTION ? new String[] {"Yes", "No"}
            : options == OK_CANCEL_OPTION ? new String[] {"OK", "Cancel"} : new String[] {"Yes", "No", "Cancel"};
        int chosen = dialog(title, String.valueOf(message), buttons, null);
        return options == OK_CANCEL_OPTION && chosen == 1 ? CANCEL_OPTION : chosen;
    }
    public static int showConfirmDialog(Component over, Object message, String title, int options, int kind) { return showConfirmDialog(over, message, title, options); }
    public static int showOptionDialog(Component over, Object message, String title, int optionType, int kind, Icon icon, Object[] options, Object initial) {
        if (options == null) return showConfirmDialog(over, message, title, optionType);
        String[] buttons = new String[options.length];
        for (int i = 0; i < buttons.length; i++) buttons[i] = String.valueOf(options[i]);
        return dialog(title, String.valueOf(message), buttons, null);
    }
    public static String showInputDialog(Object message) { return ask(message, "Input", ""); }
    public static String showInputDialog(Component over, Object message) { return ask(message, "Input", ""); }
    public static String showInputDialog(Object message, Object initial) { return ask(message, "Input", String.valueOf(initial)); }
    public static String showInputDialog(Component over, Object message, String title, int kind) { return ask(message, title, ""); }
    private static String ask(Object message, String title, String initial) {
        char[] input = new char[1024];
        initial.getChars(0, Math.min(initial.length(), 1023), input, 0);
        if (dialog(title, String.valueOf(message), new String[] {"OK", "Cancel"}, input) != 0) return null;
        int n = 0;
        while (n < input.length && input[n] != 0) n++;
        return new String(input, 0, n);
    }
}
