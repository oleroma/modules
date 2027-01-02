package oleroma.engine;

import android.app.ActivityManager;
import android.app.ApplicationExitInfo;
import android.content.Context;
import android.content.pm.PackageManager;
import android.os.Handler;
import android.os.Looper;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.util.function.Consumer;

/**
 * "Update engine": downloads the engine this project last published (engine/PHONE-UPDATES.md), checks
 * it, keeps it, and runs it in place of the one built into the app, which it goes back to after a
 * crash. Only the native library changes; a library can't be unloaded, so a change takes a new process,
 * which is the app's to start. The app calls {@link #start} first thing in its process, before anything
 * of the engine is used, and its settings show {@link #installed} and {@link #running}.
 */
public final class EngineUpdate {
    private EngineUpdate() {}

    /** Why an engine isn't run; the message is for the user. */
    public static final class Refused extends Exception {
        Refused(String message) { super(message); }
    }

    /** Why the installed engine is off. */
    public enum Off {
        BY_USER, CRASHED, NEVER_SETTLED, NOT_LOADED, REFUSED
    }

    /** The downloaded engine, as it is kept. */
    public static final class Installed {
        /** How it is named to the user: its version, and a test's branch. */
        public final String label;
        public final long build;
        /** When it was installed, ms. */
        public final long installedAt;
        /** Null while it is the engine to run from the next start on. */
        public final Off off;
        /** Only crashes after this, ms, count against it. */
        final long since;
        /** Starts on it in a row that haven't lasted yet, and whether the last process ran on it. */
        final int unsettled;
        final boolean ran;
        private final String app;

        Installed(String label, long build, long installedAt, long since, Off off, int unsettled, boolean ran, String app) {
            this.label = label;
            this.build = build;
            this.installedAt = installedAt;
            this.since = since;
            this.off = off;
            this.unsettled = unsettled;
            this.ran = ran;
            this.app = app;
        }

        Installed with(Off off, long since, int unsettled, boolean ran) {
            return new Installed(label, build, installedAt, since, off, unsettled, ran, app);
        }

        /** Why it is off, in a sentence for the user; "" while it is on. */
        public String offText() {
            if (off == null) return "";
            switch (off) {
                case BY_USER: return "You switched it off.";
                case CRASHED: return app + " crashed while it ran.";
                case NEVER_SETTLED: return app + " kept stopping right after it started.";
                case NOT_LOADED: return "Its library didn't load.";
                default: return "It didn't pass the check.";
            }
        }
    }

    /** Where engines are published; no sign-in is needed. */
    private static final String ADDRESS = "https://github.com/oleroma/modules/releases/download/engine-live/";

    /** The public half of the key they are signed with (engine/android/phone-engine.pub). */
    static final String KEY = "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEq8k08dVamUjJ4kq9wKvzGtSlsYeU"
        + "Xk7QDk+AT0WI40vhI17fXhNeRrDefk3h39ZF/qB26TincTt31XK0PX8Z0Q==";

    /** A process that lasted this long on an engine started well, ms. */
    private static final long SETTLED_MS = 20_000;
    private static final int TIMEOUT_MS = 15_000;
    /** How many of the app's last process ends to look through. */
    private static final int ENDS = 20;

    /** The engine this process was started on; null for the app's own. */
    private static volatile Installed used;
    private static volatile String note = "";
    static volatile Consumer<String> log = s -> { };

    private static EngineStore store(Context context) {
        String app = String.valueOf(context.getApplicationInfo().loadLabel(context.getPackageManager()));
        return new EngineStore(new File(context.getFilesDir(), "engine-update"), KEY, app);
    }

    /** {@link #start(Context, long)}, and {@code log} is told each {@link #note} as it comes: one comes only once the app has run a while. Main thread. */
    public static long start(Context context, long pushedAt, Consumer<String> log) {
        EngineUpdate.log = log;
        return start(context, pushedAt);
    }

    private static void say(String what) {
        note = what;
        log.accept(what);
    }

    /**
     * Picks the downloaded engine for this process, before anything of the engine is used.
     * {@code pushedAt}: when one was last pushed for development ({@link Engine#useEngineFile}), ms, 0
     * never; that one goes first when newer. Gives when the picked one was installed, 0 for none. Main thread.
     */
    public static long start(Context context, long pushedAt) {
        EngineStore store = store(context);
        Installed before = store.installed();
        if (before != null && pushedAt > before.installedAt) {
            store.notRun();
            return 0;
        }
        if (!store.start(appAt(context), before == null ? 0 : lastCrash(context))) {
            Installed now = store.installed();
            if (before != null && now == null) say("engine " + before.label + " is gone: the app was updated");
            else if (now != null && now.off != before.off) say("engine " + now.label + " is off: " + now.offText());
            return 0;
        }
        Engine.useEngine(store.library(), before.label);
        used = before;
        new Handler(Looper.getMainLooper()).postDelayed(() -> settle(store, before, !Engine.tried() || Engine.fromFile()), SETTLED_MS);
        return before.installedAt;
    }

    static void settle(EngineStore store, Installed ran, boolean loaded) {
        if (!loaded) {
            store.switchOff(Off.NOT_LOADED, ran.installedAt);
            say("engine " + ran.label + " is off: its library didn't load");
        } else {
            store.settled(ran.installedAt);
        }
    }

    /** What happened to the downloaded engine in this process, for the app's log: why it was switched off, or "". */
    public static String note() { return note; }

    /** The downloaded engine this process really runs on; null for the app's own. */
    public static String running() {
        Installed u = used;
        return u != null && Engine.fromFile() ? u.label : null;
    }

    /** The engine downloaded, running or not; null for none. */
    public static Installed installed(Context context) { return store(context).installed(); }

    /**
     * Downloads the newest engine, to run from the app's next start on; false when it is the one
     * installed. {@code library} is told its name as its library starts to come. Not on the main thread.
     * {@link Refused}: this app can't take it, in words for the user; {@link IOException}: the network's.
     */
    public static boolean update(Context context, Consumer<String> library) throws Refused, IOException {
        try {
            return store(context).update(ADDRESS, EngineUpdate::open, System.currentTimeMillis(), library);
        } catch (NotThere e) {
            throw new Refused("A new engine is just being put in place: try again in a minute.");
        }
    }

    /** Leaves it downloaded, not to run until {@link #switchOn}. As every change, from the next start on. */
    public static void switchOff(Context context) {
        EngineStore store = store(context);
        Installed s = store.installed();
        if (s != null) store.switchOff(Off.BY_USER, s.installedAt);
    }

    /** Lets it run again, its earlier crashes forgiven. */
    public static void switchOn(Context context) { store(context).switchOn(System.currentTimeMillis()); }

    /** Deletes it. */
    public static void remove(Context context) { store(context).remove(); }

    /** The address answers 404. */
    private static final class NotThere extends IOException {
        NotThere(String address) { super(address); }
    }

    private static InputStream open(String address) throws IOException {
        HttpURLConnection c = (HttpURLConnection) new URL(address).openConnection();
        c.setConnectTimeout(TIMEOUT_MS);
        c.setReadTimeout(TIMEOUT_MS);
        c.setUseCaches(false);
        int status = c.getResponseCode();
        if (status == HttpURLConnection.HTTP_NOT_FOUND) throw new NotThere(address);
        if (status != HttpURLConnection.HTTP_OK) throw new IOException("HTTP " + status);
        return c.getInputStream();
    }

    private static long appAt(Context context) {
        try {
            return context.getPackageManager().getPackageInfo(context.getPackageName(), 0).lastUpdateTime;
        } catch (PackageManager.NameNotFoundException e) {
            return Long.MAX_VALUE;
        }
    }

    /** When a process of the app last crashed, ms; 0 never, as far as Android remembers. */
    private static long lastCrash(Context context) {
        long last = 0;
        try {
            ActivityManager am = context.getSystemService(ActivityManager.class);
            for (ApplicationExitInfo end : am.getHistoricalProcessExitReasons(context.getPackageName(), 0, ENDS)) {
                if (isCrash(end.getReason(), end.getStatus())) last = Math.max(last, end.getTimestamp());
            }
        } catch (RuntimeException e) {
            return last;
        }
        return last;
    }

    /** Whether a process end is one an engine can cause, a hang included; a kill by the system or the user isn't. */
    static boolean isCrash(int reason, int status) {
        switch (reason) {
            case ApplicationExitInfo.REASON_CRASH:
            case ApplicationExitInfo.REASON_CRASH_NATIVE:
            case ApplicationExitInfo.REASON_ANR:
            case ApplicationExitInfo.REASON_INITIALIZATION_FAILURE:
                return true;
            case ApplicationExitInfo.REASON_SIGNALED:
                // ILL, TRAP, ABRT, BUS, FPE, SEGV, SYS.
                return status >= 4 && status <= 8 || status == 11 || status == 31;
            default:
                return false;
        }
    }
}
