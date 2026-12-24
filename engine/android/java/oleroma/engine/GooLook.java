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

    /**
     * The dome over a shape (engine::look::dome), which the look lights: a membrane held at the
     * shape's outline, smooth over any shape. {@code sd} is the shape's signed distance (negative
     * inside) at each of {@code w} by {@code h} cells, in cells, with the whole shape inside. A
     * bitmap's pixels, read smoothly by the look's {@code domeHeight}. Make it once a shape: it
     * takes a few milliseconds.
     */
    public static int[] dome(float[] sd, int w, int h) {
        Engine.require();
        int[] argb = Engine.J.nLookDome(sd, w, h);
        if (argb == null) throw new IllegalArgumentException(sd.length + " distances for " + w + " by " + h + " cells");
        return argb;
    }

    /**
     * The app's shader with the look put in where it says "// @look" (alone on its line), as
     * engine::look::splice does: what the look lets an app leave out (an optional uniform, or a
     * function standing in with nothing) is left out of it where the app gives its own.
     */
    public static String splice(String app) {
        StringBuilder out = new StringBuilder(app.length() + agsl().length());
        boolean done = false;
        for (String line : app.split("\n", -1)) {
            if (!done && line.trim().equals("// @look")) {
                String look = agsl();
                for (String l : look.split("\n", -1)) {
                    String name = stubOf(l);
                    if (name == null || !declares(app, name)) out.append(l).append('\n');
                }
                // The look's own last line break is the split's empty last piece's.
                out.setLength(out.length() - 1);
                if (!look.endsWith("\n")) out.append('\n');
                done = true;
            } else {
                out.append(line).append('\n');
            }
        }
        if (!done) throw new IllegalArgumentException("the app's shader has no \"// @look\" line");
        out.setLength(out.length() - 1);
        return out.toString();
    }

    /** The name a look line declares that an app may give instead: "uniform T name;" or "T name(…) { return …; }". */
    static String stubOf(String line) {
        String l = line.stripTrailing();
        if (l.isEmpty() || Character.isWhitespace(l.charAt(0))) return null;
        if (l.startsWith("uniform ") && l.endsWith(";")) {
            String[] w = l.substring(8, l.length() - 1).trim().split("\\s+");
            return w.length >= 2 ? w[1] : null;
        }
        int at = l.indexOf(") { return ");
        if (at < 0 || !l.endsWith("; }")) return null;
        String[] w = l.substring(0, at).split("\\(")[0].trim().split("\\s+");
        return w.length >= 2 ? w[1] : null;
    }

    /** Whether the app declares {@code name} itself, as a uniform or a function. */
    static boolean declares(String app, String name) {
        for (String raw : app.split("\n")) {
            String l = raw.trim();
            if (l.startsWith("//")) continue;
            String[] w = l.split("[^A-Za-z0-9_]+");
            int k = w.length > 0 && w[0].isEmpty() ? 1 : 0;
            if (w.length - k >= 3 && w[k].equals("uniform") && w[k + 2].equals(name)) return true;
            if (w.length - k >= 2 && !w[k].equals("uniform") && w[k + 1].equals(name) && l.contains(name + "(")) return true;
        }
        return false;
    }
}
