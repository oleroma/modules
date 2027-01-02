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
     * What these classes and the library agree on: the calls, and what the look takes from the app
     * (engine/android/API). An engine file, pushed or downloaded, is taken only when it says the
     * same number.
     */
    public static final int API = 29;

    private static volatile Boolean loaded;
    private static volatile Throwable failure;
    /** The engine file to load instead of the app's own, if any ({@link #useEngineFile}, {@link #useEngine}). */
    private static volatile File engineFile;
    /** What {@link #source()} calls {@link #engineFile}. */
    private static volatile String fileLabel = "";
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
            fileNote = "push older";
            return;
        }
        String api = "";
        try {
            api = new String(Files.readAllBytes(new File(pushed, "ENGINE_API").toPath()), StandardCharsets.UTF_8).trim();
        } catch (IOException ignored) {
            // No ENGINE_API: not taken.
        }
        if (!api.equals(String.valueOf(API))) {
            fileNote = "push API " + (api.isEmpty() ? "?" : api) + " not " + API + ", app build";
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
            useEngine(copy, "pushed " + new java.text.SimpleDateFormat("HH:mm:ss").format(new java.util.Date(at)));
        } catch (IOException e) {
            fileNote = "push not copied: " + e.getMessage();
        }
    }

    /**
     * Run the engine in {@code lib} instead of the app's own: a library in the app's private storage
     * that the app has checked itself ({@link EngineUpdate} does, for a downloaded one). {@code label} is
     * what {@link #source()} calls it, such as "0.55.0, downloaded". It's made read-only, as Android
     * wants of code an app loads. Call it once, before anything of the engine is used.
     */
    public static synchronized void useEngine(File lib, String label) {
        if (loaded != null) return;
        if (!lib.setReadOnly()) {
            fileNote = "can't make " + lib.getName() + " read-only";
            return;
        }
        engineFile = lib;
        fileLabel = label;
        fileNote = "";
    }

    /**
     * Which engine runs, in a short line for a debug box: the app's own, the engine file (with when it
     * was pushed, or the app's label for it), or the app's own and why a file isn't used.
     */
    public static String source() {
        if (fromFile()) return "engine: " + fileLabel;
        String note = fileNote;
        return note.isEmpty() ? "engine: app's own" : "engine: own (" + note + ")";
    }

    /** Whether the engine running is a file, pushed or downloaded. */
    public static boolean fromFile() {
        return engineFile != null && Boolean.TRUE.equals(loaded) && failure == null;
    }

    /** Whether the library was asked for yet, loaded or not. */
    static boolean tried() { return loaded != null; }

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
                        fileNote = fileLabel + " didn't load";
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

    /**
     * Starts the engine afresh while the app runs, for when something in it went wrong: the liquid from
     * calm on a graphics device of its own made anew, the motion at rest, the sound silent on a stream
     * opened anew. The app's objects ({@link GelFluid}, {@link GelSound}...) stay the ones they are, keep all
     * they were given (settings, icons, surfaces) and start afresh as each is next called, on the thread
     * that calls it. Making the graphics device ready takes a phone seconds: call {@link GelFluid#chip}
     * ({@link GelChip#prepare}) right after, on the thread that steps the liquid, so no swipe waits for
     * it. The library stays the one loaded: a new one still needs the app started again. False when there
     * is no engine, or a file older than 0.59.0: nothing happened. Any thread.
     */
    public static boolean restart() {
        return Restart.all();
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
        static native int[] nLookDome(float[] sd, int w, int h);
    }
}
