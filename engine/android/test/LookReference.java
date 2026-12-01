import java.nio.file.Files;
import java.nio.file.Path;
import oleroma.engine.GooLook;

/**
 * Checks the look ships with the Java classes (as engine.aar has it) and splices into an app's
 * shader as engine::look::splice does.
 *   java -cp <classes, with oleroma/engine/goo.agsl> LookReference <engine/rust/src/look>
 */
public final class LookReference {
    public static void main(String[] args) throws Exception {
        String want = Files.readString(Path.of(args[0]).resolve("goo.agsl"));
        if (!GooLook.agsl().equals(want)) throw new AssertionError("the look in the jar isn't goo.agsl");
        String app = "uniform float k;\n    // @look\nhalf4 main(float2 p) { return half4(look()); }\n";
        String got = GooLook.splice(app);
        String exp = "uniform float k;\n" + want + "half4 main(float2 p) { return half4(look()); }\n";
        if (!got.equals(exp)) throw new AssertionError("splice");
        System.out.println("look: AGSL ships and splices (" + want.length() + " chars)");
    }
}
