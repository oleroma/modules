package oleroma.engine;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;

/**
 * The goo's look as AGSL (oleroma/modules engine/shader/goo.look, made into AGSL there): how the goo
 * is lit and coloured, the same code oryx-win draws with. It ships in this library's jar as
 * oleroma/engine/goo.agsl, and in the library as well: a pushed engine file ({@link Engine#useEngineFile})
 * brings its own look. With no library loaded, the jar's copy is used.
 */
public final class GooLook {
    private GooLook() {}

    private static String agsl;

    /** The look's AGSL. */
    public static synchronized String agsl() {
        if (agsl == null && Engine.fromFile()) agsl = Engine.lookAgsl();
        if (agsl == null) {
            try (InputStream in = GooLook.class.getResourceAsStream("/oleroma/engine/goo.agsl")) {
                if (in == null) throw new IllegalStateException("engine.aar has no oleroma/engine/goo.agsl");
                ByteArrayOutputStream out = new ByteArrayOutputStream();
                in.transferTo(out);
                agsl = out.toString(StandardCharsets.UTF_8);
            } catch (IOException e) {
                throw new IllegalStateException("can't read the goo's look", e);
            }
        }
        return agsl;
    }

    /** The app's shader with the look put in where it says "// @look" (alone on its line). */
    public static String splice(String app) {
        StringBuilder out = new StringBuilder(app.length() + agsl().length());
        boolean done = false;
        for (String line : app.split("\n", -1)) {
            if (!done && line.trim().equals("// @look")) {
                out.append(agsl());
                if (!agsl().endsWith("\n")) out.append('\n');
                done = true;
            } else {
                out.append(line).append('\n');
            }
        }
        if (!done) throw new IllegalArgumentException("the app's shader has no \"// @look\" line");
        out.setLength(out.length() - 1);
        return out.toString();
    }
}
