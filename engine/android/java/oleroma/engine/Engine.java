package oleroma.engine;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;

/**
 * The shared engine's native library: loaded once, the first time anything of the engine is used
 * (never at class load of the app). {@link #available()} says whether it loaded; an app falls back
 * to its own code when it didn't.
 */
public final class Engine {
    private Engine() {}

    /**
     * Which calls these classes make into the library (engine/android/API). An engine file pushed
     * to the phone is taken only when it says the same number.
     */
    public static final int API = 1;

    private static volatile Boolean loaded;
    private static volatile Throwable failure;
    /** The pushed engine file to load instead of the app's own, if any ({@link #useEngineFile}). */
    private static volatile File engineFile;
    /** Why a pushed engine file isn't used, or "" when none was pushed. */
    private static volatile String fileNote = "";

    /**
     * For development builds: run an engine file pushed to {@code pushed} (libengine_jni.so and its
     * ENGINE_API, by modules' engine/dev.sh) instead of the app's own engine, when it is newer than
     * the app ({@code appUpdatedAt}, ms) and speaks the same {@link #API}. It's copied into
     * {@code privateDir} first (Android loads code only from the app's own storage). Call it once,
     * before anything of the engine is used; a new file is taken the next time the app starts.
     */
    public static synchronized void useEngineFile(File pushed, File privateDir, long appUpdatedAt) {
        if (loaded != null) return;
        File lib = new File(pushed, "libengine_jni.so");
        if (!lib.isFile()) {
            fileNote = "";
            return;
        }
        long at = lib.lastModified();
        if (at <= appUpdatedAt) {
            fileNote = "pushed engine is older than the app: using the app's own";
            return;
        }
        String api = "";
        try {
            api = new String(Files.readAllBytes(new File(pushed, "ENGINE_API").toPath()), StandardCharsets.UTF_8).trim();
        } catch (IOException ignored) {
            // No ENGINE_API: not taken.
        }
        if (!api.equals(String.valueOf(API))) {
            fileNote = "pushed engine speaks API " + (api.isEmpty() ? "?" : api) + ", the app " + API
                    + ": needs an app build";
            return;
        }
        try {
            if (!privateDir.isDirectory() && !privateDir.mkdirs()) throw new IOException("can't make " + privateDir);
            File copy = new File(privateDir, "engine-" + at + ".so");
            if (!copy.isFile() || copy.length() != lib.length()) {
                File part = new File(privateDir, "engine-" + at + ".part");
                Files.copy(lib.toPath(), part.toPath(), StandardCopyOption.REPLACE_EXISTING);
                Files.move(part.toPath(), copy.toPath(), StandardCopyOption.REPLACE_EXISTING);
            }
            File[] old = privateDir.listFiles();
            if (old != null) {
                for (File f : old) {
                    if (!f.equals(copy) && f.getName().startsWith("engine-")) f.delete();
                }
            }
            engineFile = copy;
            fileNote = "";
        } catch (IOException e) {
            fileNote = "couldn't take the pushed engine: " + e.getMessage();
        }
    }

    /**
     * Which engine runs, in a line for a debug box: the app's own, or the pushed file (with when it
     * was pushed), or why a pushed file isn't used.
     */
    public static String source() {
        File f = engineFile;
        if (f != null && Boolean.TRUE.equals(loaded) && failure == null) {
            return "pushed engine " + new java.text.SimpleDateFormat("HH:mm:ss").format(new java.util.Date(f.lastModified()));
        }
        String note = fileNote;
        return note.isEmpty() ? "app's own engine" : "app's own engine (" + note + ")";
    }

    /** Whether the engine running is a pushed file. */
    public static boolean fromFile() {
        return engineFile != null && Boolean.TRUE.equals(loaded) && failure == null;
    }

    /** Loads the library if it isn't yet. Whether it is usable. Safe from any thread. */
    public static boolean available() {
        Boolean l = loaded;
        if (l != null) return l;
        synchronized (Engine.class) {
            if (loaded == null) {
                File file = engineFile;
                if (file != null) {
                    try {
                        System.load(file.getAbsolutePath());
                        loaded = Boolean.TRUE;
                        return true;
                    } catch (Throwable t) {
                        // Its calls don't fit these classes after all: the app's own engine.
                        engineFile = null;
                        fileNote = "pushed engine didn't load: " + t.getMessage();
                    }
                }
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

    /** The look as AGSL from the library that runs (a pushed engine brings its own look). */
    static String lookAgsl() {
        if (!available()) return null;
        try {
            return J.nLookAgsl();
        } catch (Throwable t) {
            return null;
        }
    }

    static final class J {
        private J() {}
        static native String nLookAgsl();
    }
}
