package oleroma.engine;

/**
 * The shared engine's native library: loaded once, the first time anything of the engine is used
 * (never at class load of the app). {@link #available()} says whether it loaded; an app falls back
 * to its own code when it didn't.
 */
public final class Engine {
    private Engine() {}

    private static volatile Boolean loaded;
    private static volatile Throwable failure;

    /** Loads the library if it isn't yet. Whether it is usable. Safe from any thread. */
    public static boolean available() {
        Boolean l = loaded;
        if (l != null) return l;
        synchronized (Engine.class) {
            if (loaded == null) {
                try {
                    System.loadLibrary("engine_jni");
                    loaded = Boolean.TRUE;
                } catch (Throwable t) {
                    failure = t;
                    loaded = Boolean.FALSE;
                }
            }
            return loaded;
        }
    }

    private static volatile Boolean fast;

    /**
     * Whether the engine's per-frame calls run as {@code @CriticalNative} (a plain C call) here, which
     * they do on ART. False on a desktop JVM, or when the library didn't load: the calls then go
     * through ordinary JNI, with the same results.
     */
    public static boolean fastCalls() {
        Boolean f = fast;
        if (f != null) return f;
        f = available() && Calls.fast();
        fast = f;
        return f;
    }

    /** Why it didn't load; null when it did or hasn't been tried. */
    public static Throwable failure() {
        return failure;
    }

    static void require() {
        if (!available()) throw new IllegalStateException("engine_jni not loaded", failure);
    }
}
