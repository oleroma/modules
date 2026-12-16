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
        // An app's own shoal and shoalAt stand in for the look's (Swipely's icons' dip).
        String own = "uniform float shoal;\nfloat shoalAt(float2 p) {\n    return 1.0;\n}\n// @look\n";
        String mine = GooLook.splice(own);
        if (mine.split("uniform float shoal;", -1).length != 2) throw new AssertionError("shoal twice");
        if (mine.contains("float shoalAt(float2 p) { return 0.0; }")) throw new AssertionError("the look's shoalAt kept");
        if (!mine.contains("uniform float wdy;")) throw new AssertionError("wdy left out");
        System.out.println("look: AGSL ships and splices (" + want.length() + " chars)");
    }
}
