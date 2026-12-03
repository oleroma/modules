package oleroma.engine;

import java.util.HashMap;
import java.util.Map;

/**
 * The app's goo defaults, set in Goo lab and shipped in the engine (its app profile): each of the
 * app's own settings the profile holds, in the app's own key and units. A setting the user never
 * changed takes its default from here, so a new engine brings new defaults; one the user changed
 * stays until the app's "reset to defaults". Read once at start, and again after the engine file
 * changes ({@link #reload}).
 */
public final class Profile {
    private Profile() {}

    private static Map<String, Integer> values;
    private static String app = "";

    /** Names the app whose profile to read ("swipely"), and reads it. */
    public static synchronized void use(String name) {
        app = name;
        reload();
    }

    /** Reads the profile again from the engine in use. */
    public static synchronized void reload() {
        Map<String, Integer> m = new HashMap<>();
        String json = Engine.available() ? J.nJson(app) : null;
        if (json != null) parse(json, m);
        values = m;
    }

    /** The profile's value for {@code key}, or {@code fallback} when it holds none. */
    public static synchronized int get(String key, int fallback) {
        if (values == null) return fallback;
        Integer v = values.get(key);
        return v == null ? fallback : v;
    }

    /** The profile's on or off for {@code key} (any value but 0 is on), or {@code fallback}. */
    public static boolean on(String key, boolean fallback) {
        int none = Integer.MIN_VALUE;
        int v = get(key, none);
        return v == none ? fallback : v != 0;
    }

    /** {"key":number,...}: the engine writes it, flat and whole numbers only. */
    static void parse(String json, Map<String, Integer> into) {
        int i = 0;
        while (true) {
            int q = json.indexOf('"', i);
            if (q < 0) return;
            int e = json.indexOf('"', q + 1);
            int c = json.indexOf(':', e);
            if (e < 0 || c < 0) return;
            int end = c + 1;
            while (end < json.length() && ",}".indexOf(json.charAt(end)) < 0) end++;
            try {
                into.put(json.substring(q + 1, e), (int) Math.round(Double.parseDouble(json.substring(c + 1, end).trim())));
            } catch (NumberFormatException ignored) {
            }
            i = end;
        }
    }

    static final class J {
        private J() {}
        static native String nJson(String app);
    }
}
