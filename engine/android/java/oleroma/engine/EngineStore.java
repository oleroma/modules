package oleroma.engine;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.util.Properties;

/**
 * The one downloaded engine, kept in a folder private to the app, and whether it may run. It fails
 * closed: an engine runs only when its signature and its library's hash hold at that very start, and
 * anything unreadable or in doubt leaves the app on the engine it was built with.
 */
final class EngineStore {
    /** Reads an address. */
    interface Get {
        InputStream open(String address) throws IOException;
    }

    /** So many starts in a row that didn't last, whatever ended them, and the engine is off. */
    static final int MOST_UNSETTLED = 5;

    private static final String LIBRARY = "libengine_jni.so";
    private static final long MOST_MANIFEST = 16 << 10, MOST_LIBRARY = 64L << 20;

    /** The file is read and written back in one go: a download ends on a thread of its own. */
    private static final Object LOCK = new Object();

    private final File dir, pack, state, newest, work;
    /** The public key engines are signed with, and the app's name in what the user reads. */
    private final String key, app;

    EngineStore(File dir, String key, String app) {
        this.dir = dir;
        this.key = key;
        this.app = app;
        pack = new File(dir, "pack");
        work = new File(dir, "new");
        state = new File(dir, "state");
        // Kept when the engine itself is removed, so an older signed one can't come back.
        newest = new File(dir, "newest-build");
    }

    /** The installed engine's library, as {@link #start} checked it. */
    File library() { return new File(pack, LIBRARY); }

    /** The engine installed; null for none. */
    EngineUpdate.Installed installed() {
        Properties p = new Properties();
        try (InputStream in = new FileInputStream(state)) {
            p.load(in);
            String off = p.getProperty("off");
            return new EngineUpdate.Installed(
                p.getProperty("label", "?"), Long.parseLong(p.getProperty("build")), Long.parseLong(p.getProperty("installedAt")),
                Long.parseLong(p.getProperty("since")), off.isEmpty() ? null : EngineUpdate.Off.valueOf(off),
                Integer.parseInt(p.getProperty("unsettled")), Boolean.parseBoolean(p.getProperty("ran")), app);
        } catch (IOException | RuntimeException e) {
            // None, or not to be read: none runs.
            return null;
        }
    }

    /** Whole or not at all. False when it couldn't be: a start that isn't counted doesn't happen. */
    private boolean keep(EngineUpdate.Installed s) {
        Properties p = new Properties();
        p.setProperty("label", s.label);
        p.setProperty("build", String.valueOf(s.build));
        p.setProperty("installedAt", String.valueOf(s.installedAt));
        p.setProperty("since", String.valueOf(s.since));
        p.setProperty("off", s.off == null ? "" : s.off.name());
        p.setProperty("unsettled", String.valueOf(s.unsettled));
        p.setProperty("ran", String.valueOf(s.ran));
        File next = new File(dir, "state.new");
        try {
            try (OutputStream out = new FileOutputStream(next)) {
                p.store(out, null);
            }
            Files.move(next.toPath(), state.toPath(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE);
            return true;
        } catch (IOException e) {
            return false;
        }
    }

    /**
     * Whether the installed engine runs in the process starting now; counts the start when it does.
     * {@code appAt}: when the app was last installed, ms (a newer app has a newer engine: the download
     * goes). {@code crashedAt}: when a process of the app last crashed; 0 never.
     */
    boolean start(long appAt, long crashedAt) {
        synchronized (LOCK) {
            EngineUpdate.Installed s = installed();
            if (s == null || s.installedAt <= appAt) {
                remove();
                return false;
            }
            EngineUpdate.Off off = s.off;
            if (off == null) {
                if (s.ran && crashedAt > s.since) off = EngineUpdate.Off.CRASHED;
                else if (s.unsettled >= MOST_UNSETTLED) off = EngineUpdate.Off.NEVER_SETTLED;
                else if (!holds()) off = EngineUpdate.Off.REFUSED;
            }
            if (off != null) {
                keep(s.with(off, s.since, 0, false));
                return false;
            }
            return keep(s.with(null, s.since, s.unsettled + 1, true));
        }
    }

    /** The process ran on the engine installed at {@code installedAt} long enough to trust its start. */
    void settled(long installedAt) {
        synchronized (LOCK) {
            EngineUpdate.Installed s = installed();
            // (Another was installed since, for the next start: this one says nothing about it.)
            if (s != null && s.installedAt == installedAt) keep(s.with(s.off, s.since, 0, s.ran));
        }
    }

    /** The process runs on another engine: its end says nothing about this one. */
    void notRun() {
        synchronized (LOCK) {
            EngineUpdate.Installed s = installed();
            if (s != null) keep(s.with(s.off, s.since, s.unsettled, false));
        }
    }

    /** Leaves the engine installed at {@code installedAt} there, not to run until {@link #switchOn}. */
    void switchOff(EngineUpdate.Off why, long installedAt) {
        synchronized (LOCK) {
            EngineUpdate.Installed s = installed();
            if (s != null && s.installedAt == installedAt) keep(s.with(why, s.since, s.unsettled, s.ran));
        }
    }

    /** Lets it run again from the next start on, its earlier crashes forgiven. */
    void switchOn(long now) {
        synchronized (LOCK) {
            EngineUpdate.Installed s = installed();
            if (s != null) keep(s.with(null, now, 0, false));
        }
    }

    void remove() {
        synchronized (LOCK) {
            // The state first: without it nothing runs.
            state.delete();
            // All but the last build's number and a download going on, so also what an older app kept here.
            File[] inside = dir.listFiles();
            if (inside != null) for (File f : inside) if (!f.equals(newest) && !f.equals(work)) delete(f);
        }
    }

    /**
     * Installs the engine published at {@code address}, to run from the next start on; false when it is
     * the one installed. {@code library} is told its name once its library is downloaded. What was
     * installed stays when this throws.
     */
    boolean update(String address, Get get, long now, java.util.function.Consumer<String> library) throws EngineUpdate.Refused, IOException {
        delete(work);
        if (!work.mkdirs()) throw new IOException("can't make " + work);
        try {
            save(get, address + EngineManifest.FILE, new File(work, EngineManifest.FILE), MOST_MANIFEST);
            EngineManifest m = manifest(work);
            EngineUpdate.Installed have = installed();
            if (have != null && have.build == m.build) return false;
            if (m.size > MOST_LIBRARY) throw new EngineUpdate.Refused("Its size can't be right.");
            library.accept(m.label);
            save(get, address + m.file, new File(work, LIBRARY), m.size);
            check(work);
            install(m, now);
            return true;
        } finally {
            delete(work);
        }
    }

    private void install(EngineManifest m, long now) throws EngineUpdate.Refused, IOException {
        synchronized (LOCK) {
            // (Another download may have ended meanwhile.)
            fits(m);
            // The number first: should it not be kept, nothing is installed.
            Files.write(newest.toPath(), String.valueOf(m.build).getBytes(StandardCharsets.UTF_8));
            remove();
            Files.move(work.toPath(), pack.toPath());
            if (!keep(new EngineUpdate.Installed(m.label, m.build, now, now, null, 0, false, app))) throw new IOException("no room to keep it");
        }
    }

    private static void save(Get get, String address, File to, long most) throws EngineUpdate.Refused, IOException {
        try (InputStream in = get.open(address); OutputStream out = new FileOutputStream(to)) {
            byte[] part = new byte[1 << 16];
            long total = 0;
            for (int n; (n = in.read(part)) >= 0; ) {
                total += n;
                if (total > most) throw new EngineUpdate.Refused("Its file is larger than it should be.");
                out.write(part, 0, n);
            }
        }
    }

    /** What the engine in {@code folder} says it is, once its signature holds and this app can run it. */
    private EngineManifest manifest(File folder) throws EngineUpdate.Refused, IOException {
        EngineManifest m = EngineManifest.read(Files.readAllBytes(new File(folder, EngineManifest.FILE).toPath()), key, app);
        fits(m);
        return m;
    }

    private void fits(EngineManifest m) throws EngineUpdate.Refused {
        if (m.build < newestBuild()) throw new EngineUpdate.Refused("It is older than the last one installed.");
    }

    /** All of it: {@link #manifest}, and its library is the one it names. */
    private void check(File folder) throws EngineUpdate.Refused, IOException {
        EngineManifest m = manifest(folder);
        File library = new File(folder, LIBRARY);
        if (library.length() != m.size || !hash(library).equals(m.sha256)) throw new EngineUpdate.Refused("Its file is damaged.");
    }

    private boolean holds() {
        try {
            check(pack);
            return true;
        } catch (Exception e) {
            // Whatever goes wrong in the check, an engine that isn't proven doesn't run.
            return false;
        }
    }

    /** The highest build installed so far; 0 none. One that can't be read lets none run. */
    private long newestBuild() {
        if (!newest.exists()) return 0;
        try {
            return Long.parseLong(new String(Files.readAllBytes(newest.toPath()), StandardCharsets.UTF_8).trim());
        } catch (IOException | NumberFormatException e) {
            return Long.MAX_VALUE;
        }
    }

    /** SHA-256 as the manifest writes it. */
    static String hash(File file) throws IOException {
        try (InputStream in = new FileInputStream(file)) {
            MessageDigest digest = MessageDigest.getInstance("SHA-256");
            byte[] part = new byte[1 << 16];
            for (int n; (n = in.read(part)) >= 0; ) digest.update(part, 0, n);
            StringBuilder hex = new StringBuilder();
            for (byte b : digest.digest()) hex.append(Character.forDigit((b >> 4) & 15, 16)).append(Character.forDigit(b & 15, 16));
            return hex.toString();
        } catch (GeneralSecurityException e) {
            throw new IOException(e);
        }
    }

    private static void delete(File f) {
        File[] inside = f.listFiles();
        if (inside != null) for (File g : inside) delete(g);
        f.delete();
    }
}
