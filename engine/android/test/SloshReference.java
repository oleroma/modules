import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import oleroma.engine.Engine;
import oleroma.engine.GelSlosh;

/**
 * Runs engine/spec/slosh's scenes through the Java bridge and checks every value against swipely's
 * own, bit for bit.
 *   java -Djava.library.path=<dir of libengine_jni> -cp <classes> SloshReference <engine/spec>
 */
public final class SloshReference {
    public static void main(String[] args) throws Exception {
        Path dir = Path.of(args.length > 0 ? args[0] : "../spec").resolve("slosh");
        if (!Engine.available()) throw new IllegalStateException("library didn't load", Engine.failure());
        List<String> rows = Files.readAllLines(dir.resolve("frames.csv"));
        int r = 1, values = 0, n = 0;
        GelSlosh s = null;
        // slosh settleMs curve inertiaMs drift turbulence finer drive squash
        float[] m = new float[9];
        float bvx = 0, bvy = 0, fvx = 0, fvy = 0, flat = 0, angle = 0;
        float[] grid = new float[4];
        boolean gridOn = false, noise = true;
        long switches = 0;
        String scene = "";
        String[] keys = {"slosh", "settleMs", "curve", "inertiaMs", "drift", "turbulence", "finer", "drive", "squash"};
        float[] defaults = {0f, 3000f, 0.6f, 700f, 1f, 0.6f, 0.4f, 0.8f, 0f};
        for (String raw : Files.readAllLines(dir.resolve("scenes.txt"))) {
            String line = raw.split("#", 2)[0].trim();
            if (line.isEmpty()) continue;
            String[] w = line.split("\\s+");
            switch (w[0]) {
                case "scene":
                    if (s != null) s.close();
                    s = new GelSlosh(w.length > 2 ? Long.parseLong(w[2]) : 11L);
                    scene = w[1];
                    m = defaults.clone();
                    bvx = bvy = fvx = fvy = flat = angle = 0f;
                    gridOn = false;
                    noise = true;
                    switches = 0;
                    n = 0;
                    break;
                case "motion":
                    for (int k = 1; k < w.length; k++) {
                        String[] kv = w[k].split("=");
                        int at = List.of(keys).indexOf(kv[0]);
                        if (at < 0) throw new IllegalArgumentException("motion " + kv[0]);
                        m[at] = Float.parseFloat(kv[1]);
                    }
                    break;
                case "body": bvx = f(w[1]); bvy = f(w[2]); break;
                case "finger": fvx = f(w[1]); fvy = f(w[2]); break;
                case "switch": switches++; break;
                case "grid": gridOn = true; for (int k = 0; k < 4; k++) grid[k] = f(w[1 + k]); break;
                case "nogrid": gridOn = false; break;
                case "shape": flat = f(w[1]); angle = f(w[2]); break;
                case "noise": noise = w[1].equals("1"); break;
                case "step": {
                    int count = w.length > 2 ? Integer.parseInt(w[2]) : 1;
                    for (int c = 0; c < count; c++) {
                        s.step(m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8], bvx, bvy, fvx, fvy, switches, f(w[1]), noise,
                            gridOn, grid[0], grid[1], grid[2], grid[3], flat, angle);
                        n++;
                        String[] e = rows.get(r++).split(",");
                        if (!e[0].equals(scene) || Integer.parseInt(e[1]) != n) throw new AssertionError(scene + " step " + n + " is " + e[0] + " " + e[1]);
                        float[] got = {s.getEnergy(), s.getDriftX(), s.getDriftY(), s.getDriftWay(), s.getClock(), s.getSlipX(), s.getSlipY(),
                            s.getSpin(), s.getVelX(), s.getVelY(), s.getFlowX(), s.getFlowY(), s.getOffsetX(), s.getOffsetY(), s.getTime(),
                            s.getWarp(), s.getZoom(), s.getM00(), s.getM01(), s.getM10(), s.getM11(), s.getW1x(), s.getW1y(), s.getW2x(), s.getW2y()};
                        for (int k = 0; k < got.length; k++) {
                            float want = f(e[2 + k]);
                            if (Float.floatToIntBits(got[k]) != Float.floatToIntBits(want) && got[k] != want)
                                throw new AssertionError(scene + " step " + n + " column " + k + ": bridge " + got[k] + ", swipely " + want);
                            values++;
                        }
                    }
                    break;
                }
                default: throw new IllegalArgumentException("unknown op: " + line);
            }
        }
        if (s != null) s.close();
        if (r != rows.size()) throw new AssertionError("ran " + (r - 1) + " steps, swipely " + (rows.size() - 1));
        System.out.printf("surface liquid matches swipely through the bridge: %d of %d values bit for bit%n", values, values);
    }

    static float f(String s) { return Float.parseFloat(s); }
}
