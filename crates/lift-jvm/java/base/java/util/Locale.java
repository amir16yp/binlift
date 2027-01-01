package java.util;
public final class Locale implements java.io.Serializable {
    private final String language, country;
    public Locale(String language) { this(language, ""); }
    public Locale(String language, String country) { this.language = language.toLowerCase(); this.country = country.toUpperCase(); }
    public static final Locale US = new Locale("en", "US"), ROOT = new Locale(""), ENGLISH = new Locale("en");
    public static Locale getDefault() { return US; }
    public static Locale forLanguageTag(String tag) {
        String[] p = tag.split("-");
        return new Locale(p[0].equals("und") ? "" : p[0], p.length > 1 ? p[p.length - 1] : "");
    }
    public String getLanguage() { return language; }
    public String getCountry() { return country; }
    public String toString() { return country.isEmpty() ? language : language + "_" + country; }
    public String toLanguageTag() { return language.isEmpty() ? "und" : country.isEmpty() ? language : language + "-" + country; }
    public String getDisplayName() { return language.equals("en") ? country.isEmpty() ? "English" : "English (" + country + ")" : toLanguageTag(); }
    public boolean equals(Object o) { return o instanceof Locale && o.toString().equals(toString()); }
    public int hashCode() { return toString().hashCode(); }
}
