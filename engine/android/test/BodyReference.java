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
        stepMatchesItsCalls();
        System.out.println("calls: " + (Engine.fastCalls() ? "critical natives" : "plain JNI (not ART)"));
    }

    /** step() gives exactly what configure, rimSprings and advanceTo give, frame by frame. */
    static void stepMatchesItsCalls() {
        try (GelBody a = new GelBody(); GelBody b = new GelBody()) {
            long now = 0;
            int compared = 0;
            for (int f = 0; f < 600; f++) {
                now += 8 + (f % 5);
                float hz = 3f + (f / 100) * 0.7f, settle = 300f + (f / 150) * 60f;
                float tension = 300f + (f / 120) * 200f, damp = 0.2f + (f / 200) * 0.1f, skin = (f / 300) * 0.4f;
                if (f % 90 == 10) {
                    float way = (f % 180 == 10) ? 1f : -1f;
                    a.kick(way, 1.2f, 0.8f, GelBody.MAX_SWING, 3, f % 270 == 10);
                    b.kick(way, 1.2f, 0.8f, GelBody.MAX_SWING, 3, f % 270 == 10);
                }
                if (f % 130 == 50) {
                    float[] dv = {0.3f, -0.2f, 0.1f, 0f, 0.05f, -0.4f};
                    a.push(dv);
                    b.push(dv);
                }
                a.configure(hz, settle);
                a.rimSprings(tension, damp, skin);
                a.advanceTo(now);
                b.step(now, hz, settle, tension, damp, skin);
                float[] x = values(a), y = values(b);
                for (int i = 0; i < x.length; i++) {
                    if (Float.floatToIntBits(x[i]) != Float.floatToIntBits(y[i]))
                        throw new AssertionError("step differs at frame " + f + " value " + i + ": " + y[i] + " vs " + x[i]);
                    compared++;
                }
            }
            System.out.println("step() = configure + rimSprings + advanceTo: " + compared + " values bit for bit");
        }
    }

    static float[] values(GelBody b) {
        float[] r = new float[25];
        r[0] = b.getSwing(); r[1] = b.getSwingVel(); r[2] = b.getFlat(); r[3] = b.getFlatVel();
        for (int j = 0; j < GelBody.RIMS; j++) { r[4 + j] = b.rim(j); r[9 + j] = b.rimVel(j); }
        r[14] = b.getAwake() ? 1f : 0f; r[15] = b.getEnergy(); r[16] = b.getLevel(); r[17] = b.getRimHz();
        r[18] = b.getHz(); r[19] = b.getSettleMs(); r[20] = b.getKicks(); r[21] = b.getWay(); r[22] = b.getGain();
        r[23] = b.getSwingQuad(); r[24] = b.getFlatQuad();
        return r;
    }

    static float f(String[] w, int i) { return Float.parseFloat(w[i]); }
}
