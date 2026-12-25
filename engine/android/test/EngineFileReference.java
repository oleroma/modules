import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import oleroma.engine.Engine;
import oleroma.engine.GooLook;

/**
 * Checks a pushed engine file (engine/dev.sh) is taken only when it should be, and runs when it is.
 *   java -cp <classes> EngineFileReference <built library> <engine/rust/src/look> <case>
 * case: "taken" (newer, same API), "old" (older than the app), "api" (another API), "downloaded" (one
 * the app checked itself), "broken" (such a one that isn't a library: the app's own runs). One case a run:
 * the engine loads once per process.
 */
public final class EngineFileReference {
    public static void main(String[] args) throws Exception {
        Path lib = Path.of(args[0]);
        String want = Files.readString(Path.of(args[1]).resolve("goo.agsl"));
        String c = args[2];
        if (c.equals("downloaded") || c.equals("broken")) {
            downloaded(lib, c.equals("broken"));
            return;
        }
        Path root = Files.createTempDirectory("engine-file");
        Path pushed = Files.createDirectories(root.resolve("pushed"));
        File own = root.resolve("own").toFile();
        Files.copy(lib, pushed.resolve("libengine_jni.so"));
        Files.writeString(pushed.resolve("ENGINE_API"), c.equals("api") ? (Engine.API + 1) + "\n" : Engine.API + "\n");
        long pushedAt = pushed.resolve("libengine_jni.so").toFile().lastModified();
        long appAt = c.equals("old") ? pushedAt + 1000 : pushedAt - 1000;
        Engine.useEngineFile(pushed.toFile(), own, appAt);
        boolean ok = Engine.available();
        if (c.equals("taken")) {
            if (!ok || !Engine.fromFile()) throw new AssertionError("the pushed engine wasn't run: " + Engine.source());
            if (!new File(own, "engine-" + pushedAt + ".so").isFile()) throw new AssertionError("not copied in");
            if (!GooLook.agsl().equals(want)) throw new AssertionError("the pushed engine's look");
        } else {
            if (Engine.fromFile()) throw new AssertionError(c + ": the pushed engine was run");
            String why = c.equals("old") ? "push older" : "app build";
            if (!Engine.source().contains(why)) throw new AssertionError(c + ": " + Engine.source());
        }
        System.out.println("engine file (" + c + "): " + Engine.source());
    }

    private static void downloaded(Path lib, boolean broken) throws Exception {
        Path file = Files.createTempDirectory("engine-file").resolve("libengine_jni.so");
        if (broken) Files.writeString(file, "not a library");
        else Files.copy(lib, file);
        Engine.useEngine(file.toFile(), "1.2.3, downloaded");
        Engine.available();
        if (Engine.fromFile() == broken) throw new AssertionError(Engine.source());
        String want = broken ? "1.2.3, downloaded didn't load" : "engine: 1.2.3, downloaded";
        if (!Engine.source().contains(want)) throw new AssertionError(Engine.source());
        if (!isReadOnly(file)) {
            throw new AssertionError("a loaded engine can be written to");
        }
        System.out.println("engine file (" + (broken ? "broken" : "downloaded") + "): " + Engine.source());
    }

    /** By its attribute, as root may write to any file (and Windows has no owner's bits). */
    private static boolean isReadOnly(Path file) throws Exception {
        if (!file.getFileSystem().supportedFileAttributeViews().contains("posix")) return !Files.isWritable(file);
        return !Files.getPosixFilePermissions(file).contains(java.nio.file.attribute.PosixFilePermission.OWNER_WRITE);
    }
}
