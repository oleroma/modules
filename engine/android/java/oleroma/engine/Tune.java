package oleroma.engine;

/**
 * Live tuning: the engine's hidden physics, liquid, look and sound numbers, read from a JSON file
 * while the app runs, with no build. Call {@link #watch} once with the file's path (the engine writes
 * {@code tune-knobs.json}, the list of every knob, next to it), then poll {@link #generation} once a
 * frame: when it changes, apply the app's settings again so numbers read only then take effect.
 * {@link #status} is one line for a debug box. Every call does nothing when the engine isn't loaded.
 */
public final class Tune {
    private Tune() {}

    /** Starts watching the tune file at {@code path}; a second call only moves to another file. */
    public static void watch(String path) {
        if (Engine.available()) J.nWatch(path);
    }

    /** Goes up by one each time the tuned values change (0 before any change). */
    public static int generation() {
        return Engine.available() ? J.nGeneration() : 0;
    }

    /** What the last look at the file found ("" before {@link #watch}). */
    public static String status() {
        if (!Engine.available()) return "";
        String s = J.nStatus();
        return s == null ? "" : s;
    }

    static final class J {
        private J() {}
        static native void nWatch(String path);
        static native int nGeneration();
        static native String nStatus();
    }
}
