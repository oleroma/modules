import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import oleroma.engine.Engine;
import oleroma.engine.GooLook;

/**
 * Checks a pushed engine file (engine/dev.sh) is taken only when it should be, and runs when it is.
 *   java -cp <classes> EngineFileReference <built library> <engine/rust/src/look> <case>
 * case: "taken" (newer, same API), "old" (older than the app), "api" (another API). One case a run:
 * the engine loads once per process.
 */
public final class EngineFileReference {
    public static void main(String[] args) throws Exception {
        Path lib = Path.of(args[0]);
        String want = Files.readString(Path.of(args[1]).resolve("goo.agsl"));
        String c = args[2];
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
            String why = c.equals("old") ? "older than the app" : "needs an app build";
            if (!Engine.source().contains(why)) throw new AssertionError(c + ": " + Engine.source());
        }
        System.out.println("engine file (" + c + "): " + Engine.source());
    }
}
