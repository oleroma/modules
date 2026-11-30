import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import oleroma.engine.Engine;
import oleroma.engine.GelGovernor;

/**
 * Runs engine/spec/governor's scenes through the Java bridge (GelGovernor) and checks every row of
 * expected.csv, with the same made-up device as the Rust test (governor_reference.rs).
 *   java -Djava.library.path=<dir of libengine_jni> -cp <classes> GovernorReference <engine/spec>
 */
public final class GovernorReference {
    static float work(GelGovernor g, float fixed, float liquid) {
        float c = g.liquidCells() / 40.0f;
        float steps = Math.min((float) g.liquidHz() / (float) g.fps(), 1.0f);
        return fixed + liquid * c * c * c * steps * (0.5f + 0.5f * g.sparkles()) + 0.3f * (float) (g.rimLobes() - 2);
    }

    static String row(String name, int frame, GelGovernor g) {
        return name + "," + frame + "," + g.rung() + "," + g.fps() + "," + g.liquidCells() + "," + g.liquidHz() + ","
            + Math.round(g.sparkles() * 100.0f) + "," + g.rimLobes() + "," + g.downs() + "," + g.ups();
    }

    public static void main(String[] args) throws Exception {
        Path dir = Path.of(args.length > 0 ? args[0] : "../spec").resolve("governor");
        if (!Engine.available()) throw new IllegalStateException("library didn't load", Engine.failure());
        List<String> got = new ArrayList<>();
        got.add("scene,frame,rung,fps,cells,liquid_hz,sparkles,rim_lobes,downs,ups");
        for (String line : Files.readAllLines(dir.resolve("scenes.txt"))) {
            if (line.startsWith("#") || line.isBlank()) continue;
            String[] w = line.trim().split("\\s+");
            String name = w[0];
            int mode, cap = 0;
            switch (w[1]) {
                case "battery" -> mode = GelGovernor.BATTERY;
                case "normal" -> mode = GelGovernor.BALANCED;
                case "performance" -> mode = GelGovernor.SMOOTH;
                default -> { mode = GelGovernor.CUSTOM; cap = Integer.parseInt(w[1].substring("custom:".length())); }
            }
            try (GelGovernor g = new GelGovernor()) {
                g.set(mode, cap, Integer.parseInt(w[2]), Integer.parseInt(w[3]), Integer.parseInt(w[4]), Integer.parseInt(w[5]), Integer.parseInt(w[6]));
                int frame = 0;
                for (int s = 7; s < w.length; s++) {
                    if (w[s].equals("pause")) {
                        g.frame(1.0f, 1000.0f);
                        got.add(row(name, frame, g));
                        continue;
                    }
                    String[] a = w[s].split("[x+]");
                    int n = Integer.parseInt(a[0]);
                    float fixed = Float.parseFloat(a[1]), liquid = Float.parseFloat(a[2]);
                    for (int i = 0; i < n; i++) {
                        if (g.fps() < 24) throw new AssertionError(name + ": " + g.fps() + " fps");
                        float ms = work(g, fixed, liquid);
                        g.frame(ms, Math.max(ms, 1000.0f / (float) g.fps()));
                        frame++;
                        if ((i + 1) % 120 == 0 && i + 1 != n) got.add(row(name, frame, g));
                    }
                    got.add(row(name, frame, g));
                }
            }
        }
        List<String> want = Files.readAllLines(dir.resolve("expected.csv"));
        for (int i = 0; i < Math.max(got.size(), want.size()); i++) {
            String g = i < got.size() ? got.get(i) : "(none)", w = i < want.size() ? want.get(i) : "(none)";
            if (!g.equals(w)) throw new AssertionError("expected.csv line " + (i + 1) + ": bridge " + g + ", spec " + w);
        }
        System.out.println("governor: " + (want.size() - 1) + " rows match");
    }
}
