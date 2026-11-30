import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import oleroma.engine.Engine;
import oleroma.engine.GelBody;

/**
 * Runs engine/spec/body/scenes.txt through the Java bridge (the code apps call) and checks every
 * value against the traces swipely's own Kotlin wrote. Same scenes and tolerance as the Rust test.
 *   java -Djava.library.path=<dir of libengine_jni> -cp <classes> BodyReference <engine/spec/body>
 */
public final class BodyReference {
    static final float ABS = 2e-6f, REL = 2e-5f;

    public static void main(String[] args) throws Exception {
        Path dir = Path.of(args.length > 0 ? args[0] : "../spec/body");
        if (!Engine.available()) throw new IllegalStateException("library didn't load", Engine.failure());
        List<String> lines = Files.readAllLines(dir.resolve("scenes.txt"));
        GelBody body = null;
        long now = 0;
        String name = null;
        List<float[]> rows = new ArrayList<>();
        int scenes = 0, frames = 0, exact = 0, values = 0;
        float worst = 0f;
        for (int li = 0; li <= lines.size(); li++) {
            String line = li < lines.size() ? lines.get(li).split("#", 2)[0].trim() : "scene";
            if (line.isEmpty()) continue;
            String[] w = line.split("\\s+");
            if (w[0].equals("scene")) {
                if (name != null) {
                    List<String> csv = Files.readAllLines(dir.resolve(name + ".csv"));
                    if (csv.size() - 1 != rows.size()) throw new AssertionError(name + ": " + rows.size() + " frames, swipely " + (csv.size() - 1));
                    String[] header = csv.get(0).split(",");
                    for (int i = 0; i < rows.size(); i++) {
                        String[] want = csv.get(i + 1).split(",");
                        float[] got = rows.get(i);
                        for (int c = 0; c < got.length; c++) {
                            float e = Float.parseFloat(want[c]), g = got[c];
                            float d = Math.abs(g - e), allowed = ABS + REL * Math.abs(e);
                            if (!(d <= allowed)) throw new AssertionError(name + " t " + want[0] + " " + header[c] + ": bridge " + g + " swipely " + e);
                            values++;
                            if (Float.floatToIntBits(g) == Float.floatToIntBits(e)) exact++;
                            worst = Math.max(worst, d / allowed);
                        }
                    }
                    scenes++;
                    frames += rows.size();
                    body.close();
                }
                if (li == lines.size()) break;
                name = w[1];
                rows.clear();
                body = new GelBody();
                now = 0;
                body.advanceTo(now);
                continue;
            }
            switch (w[0]) {
                case "configure": body.configure(f(w, 1), f(w, 2)); break;
                case "springs": body.rimSprings(f(w, 1), f(w, 2), f(w, 3)); break;
                case "kick": body.kick(f(w, 1), f(w, 2), f(w, 3), f(w, 4), Integer.parseInt(w[5]), w[6].equals("1")); break;
                case "push": {
                    float[] dv = new float[GelBody.RIMS + 1];
                    for (int i = 0; i < dv.length; i++) dv[i] = f(w, i + 1);
                    body.push(dv);
                    break;
                }
                case "tug": body.tug(f(w, 1)); break;
                case "reset": body.reset(); break;
                case "frame": {
                    long dt = Long.parseLong(w[1]);
                    int count = w.length > 2 ? Integer.parseInt(w[2]) : 1;
                    for (int k = 0; k < count; k++) {
                        now += dt;
                        body.advanceTo(now);
                        float[] r = new float[19];
                        r[0] = now;
                        r[1] = body.getSwing(); r[2] = body.getSwingVel(); r[3] = body.getFlat(); r[4] = body.getFlatVel();
                        for (int j = 0; j < GelBody.RIMS; j++) { r[5 + j] = body.rim(j); r[10 + j] = body.rimVel(j); }
                        r[15] = body.getAwake() ? 1f : 0f; r[16] = body.getEnergy(); r[17] = body.getLevel(); r[18] = body.getRimHz();
                        rows.add(r);
                    }
                    break;
                }
                default: throw new IllegalArgumentException("unknown op: " + line);
            }
        }
        if (scenes < 7) throw new AssertionError("expected the 7 reference scenes, ran " + scenes);
        System.out.printf("bridge matches swipely: %d scenes, %d frames, %d of %d values bit for bit, worst %.0f%% of tolerance%n",
                scenes, frames, exact, values, worst * 100);
    }

    static float f(String[] w, int i) { return Float.parseFloat(w[i]); }
}
