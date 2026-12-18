import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import oleroma.engine.Engine;
import oleroma.engine.GelBody;
import oleroma.engine.GelChip;
import oleroma.engine.GelPhysics;
import oleroma.engine.GelTaps;
import oleroma.engine.GelTrail;

/**
 * Runs engine/spec/trail (scenes, cues, physics) and engine/spec/taps through the Java bridge, the
 * code apps call, and checks every value against swipely's own traces. Same tolerance as the Rust tests.
 *   java -Djava.library.path=<dir of libengine_jni> -cp <classes> TrailReference <engine/spec>
 */
public final class TrailReference {
    static final float ABS = 2e-6f, REL = 2e-5f;
    static int values, exact;
    static float worst;

    public static void main(String[] args) throws Exception {
        Path spec = Path.of(args.length > 0 ? args[0] : "../spec");
        if (!Engine.available()) throw new IllegalStateException("library didn't load", Engine.failure());
        scenes(spec.resolve("trail"));
        physics(spec.resolve("trail"));
        taps(spec.resolve("taps"));
        gelBody();
        budget();
        System.out.printf("trail, physics and taps match swipely through the bridge: %d of %d values bit for bit, worst %.0f%% of tolerance%n",
                exact, values, worst * 100);
    }

    /** The gel body from the engine's settings (its Gel body group), an item's own over them. */
    static void gelBody() {
        float[] vals = GelChip.appValues("swipely", new String[0], new float[0]);
        GelPhysics e = GelPhysics.ofEngine(vals, null, null, null, null, null, null, null, null, null, null, null, null, null, null);
        GelPhysics own = GelPhysics.of(38, 32, 400, 151, 137, 100, 100, 400, 72, null, 100, null, 40, 50);
        if (e == null) throw new AssertionError("the engine's gel body swings");
        check("overshoot", e.getOvershoot(), own.getOvershoot());
        check("squash", e.getSquash(), own.getSquash());
        check("hz", e.getHz(), own.getHz());
        check("settle", e.getSettleMs(), own.getSettleMs());
        if (GelPhysics.ofEngine(vals, 0, 0, null, null, null, null, null, null, null, null, null, null, null, null) != null)
            throw new AssertionError("an item's own Elasticity and Softness 0 keep it still");
        if (GelPhysics.ofEngine(new float[3], null, null, null, null, null, null, null, null, null, null, null, null, null, null) != null)
            throw new AssertionError("not the engine's settings");
    }

    /** The Performance group's level and what it spends, from the settings alone. */
    static void budget() {
        float[] vals = GelChip.appValues("swipely", new String[0], new float[0]);
        float[] out = new float[8];
        if (!GelChip.budget(vals, GelChip.BATTERY, out)) throw new AssertionError("budget");
        if (out[0] != 0f || out[1] != 30f || out[6] != 0f) throw new AssertionError("battery saver: level 0, 30 fps, no liquid rim");
        if (!GelChip.budget(vals, GelChip.NORMAL, out) || out[0] != 1f || out[6] != 1f) throw new AssertionError("balanced");
        float balancedCells = out[4];
        if (!GelChip.budget(vals, GelChip.PERFORMANCE, out) || out[0] != 2f || out[4] < balancedCells)
            throw new AssertionError("smooth: as fine as balanced or finer");
        if (GelChip.budget(new float[3], GelChip.NORMAL, out)) throw new AssertionError("not the engine's settings");
    }

    static void check(String what, float got, float want) {
        boolean ok = (Float.isNaN(got) && Float.isNaN(want)) || Math.abs(got - want) <= ABS + REL * Math.abs(want);
        if (!ok) throw new AssertionError(what + ": bridge " + got + " swipely " + want);
        values++;
        if (Float.floatToIntBits(got) == Float.floatToIntBits(want)) exact++;
        else if (!Float.isNaN(want)) worst = Math.max(worst, Math.abs(got - want) / (ABS + REL * Math.abs(want)));
    }

    static List<String[]> ops(Path file) throws Exception {
        List<String[]> out = new ArrayList<>();
        for (String raw : Files.readAllLines(file)) {
            String line = raw.split("#", 2)[0].trim();
            if (!line.isEmpty()) out.add(line.split("\\s+"));
        }
        return out;
    }

    static List<String[]> csv(Path file) throws Exception {
        List<String> lines = Files.readAllLines(file);
        List<String[]> out = new ArrayList<>();
        for (String l : lines.subList(1, lines.size())) out.add(l.split(",", -1));
        return out;
    }

    static Integer opt(String s) { return s.equals("-") ? null : Integer.valueOf(s); }

    static GelPhysics physicsOf(String[] a, int from) {
        return GelPhysics.of(opt(a[from]), opt(a[from + 1]), opt(a[from + 2]), opt(a[from + 3]), opt(a[from + 4]), opt(a[from + 5]),
                opt(a[from + 6]), opt(a[from + 7]), opt(a[from + 8]), opt(a[from + 9]), opt(a[from + 10]), opt(a[from + 11]),
                opt(a[from + 12]), opt(a[from + 13]));
    }

    static void scenes(Path dir) throws Exception {
        GelTaps taps = new GelTaps();
        List<String[]> cues = csv(dir.resolve("cues.csv"));
        int cue = 0;
        GelTrail trail = null;
        GelPhysics physics = null;
        int lobes = 3;
        long now = 0;
        String name = null;
        List<String[]> want = null;
        int row = 0;
        float[] ms = new float[GelTaps.MAX], level = new float[GelTaps.MAX];
        for (String[] w : ops(dir.resolve("scenes.txt"))) {
            switch (w[0]) {
                case "scene":
                    if (want != null && row != want.size()) throw new AssertionError(name + ": " + row + " steps, swipely " + want.size());
                    if (trail != null) trail.close();
                    name = w[1];
                    want = csv(dir.resolve(name + ".csv"));
                    row = 0;
                    trail = new GelTrail();
                    physics = null;
                    lobes = 3;
                    now = 0;
                    break;
                case "physics": physics = physicsOf(w, 1); break;
                case "nophysics": physics = null; break;
                case "lobes": lobes = Integer.parseInt(w[1]); break;
                case "reset": trail.reset(); break;
                case "liquid": {
                    float[] push = null;
                    if (!w[5].equals("-")) {
                        push = new float[6];
                        for (int i = 0; i < 6; i++) push[i] = Float.parseFloat(w[5 + i]);
                    }
                    trail.liquidPush(physics, f(w[1]), f(w[2]), push, f(w[3]), f(w[4]), lobes);
                    break;
                }
                case "cue": {
                    int to = Integer.parseInt(w[1]);
                    long delay = w.length > 3 ? Long.parseLong(w[3]) : 0;
                    trail.cue(to, physics, now, taps);
                    Arrays.fill(ms, 0f);
                    Arrays.fill(level, 0f);
                    int n = taps.take(now + delay, f(w[2]), ms, level);
                    String[] e = cues.get(cue++);
                    if (!e[0].equals(name)) throw new AssertionError("cue " + cue + " in " + name + ", swipely " + e[0]);
                    String at = name + " cue t " + now + " ";
                    check(at + "n", n, f(e[5]));
                    for (int i = 0; i < GelTaps.MAX; i++) {
                        check(at + "ms" + i, ms[i], f(e[6 + 2 * i]));
                        check(at + "level" + i, level[i], f(e[7 + 2 * i]));
                    }
                    break;
                }
                case "step": {
                    int to = Integer.parseInt(w[1]);
                    long dt = Long.parseLong(w[2]);
                    int count = w.length > 3 ? Integer.parseInt(w[3]) : 1;
                    float finger = w.length > 4 ? f(w[4]) : Float.NaN;
                    for (int k = 0; k < count; k++) {
                        now += dt;
                        boolean moving = trail.step(to, now, physics, finger, lobes);
                        GelTrail t = trail;
                        GelBody b = t.getBody();
                        float[] got = {now, t.getHead(), t.getTail(), t.getSize(), t.getBounce(), t.getSquash(), t.getRim3x(),
                                t.getRim3y(), t.getRim4x(), t.getRim4y(), t.getRimSize(), t.getHeadBefore(), t.getStepMs(),
                                t.getDirection(), b.getSwing(), b.getFlat(), b.getAwake() ? 1f : 0f, moving ? 1f : 0f};
                        String[] e = want.get(row++);
                        for (int c = 0; c < got.length; c++) check(name + " t " + now + " column " + c, got[c], f(e[c]));
                        boolean rimmed = t.getRim3x() != 0f || t.getRim3y() != 0f || t.getRim4x() != 0f || t.getRim4y() != 0f;
                        if (rimmed != t.getRimmed()) throw new AssertionError(name + " t " + now + ": rimmed");
                    }
                    break;
                }
                default: throw new IllegalArgumentException("unknown op: " + String.join(" ", w));
            }
        }
        if (cue != cues.size()) throw new AssertionError("ran " + cue + " cues, swipely " + cues.size());
        trail.close();
        taps.close();
    }

    static void physics(Path dir) throws Exception {
        List<String[]> settings = ops(dir.resolve("physics.txt"));
        List<String[]> want = csv(dir.resolve("physics.csv"));
        for (int i = 0; i < settings.size(); i++) {
            GelPhysics p = physicsOf(settings.get(i), 0);
            String[] e = want.get(i);
            if (p == null) {
                if (!e[1].equals("null")) throw new AssertionError(e[0] + ": bridge null");
                continue;
            }
            float[] got = {p.getOvershoot(), p.getSquash(), p.getHz(), p.getSettleMs(), p.getThrowK(), p.getCarry(), p.getBuildTop(),
                    p.getTension(), p.getModeDamp(), p.getRim(), p.getBreath(), p.getLiquidRim(), p.getSkinTension(), p.getSkinYield(),
                    p.throwGain(Float.NaN), p.throwGain(0f), p.throwGain(3f), p.throwGain(6f), p.throwGain(12f), p.throwGain(40f),
                    p.lobes(2), p.lobes(3), p.lobes(4)};
            for (int c = 0; c < got.length; c++) check("physics " + e[0] + " column " + c, got[c], f(e[c + 2]));
            // The statics give the same as of().
            String[] a = settings.get(i);
            check("hzOf", GelPhysics.hzOf(opt(a[2]), opt(a[4])), p.getHz());
            check("settleOf", GelPhysics.settleOf(opt(a[3])), p.getSettleMs());
            check("tensionOf", GelPhysics.tensionOf(opt(a[8]), opt(a[4])), p.getTension());
            check("modeDampOf", GelPhysics.modeDampOf(opt(a[9])), p.getModeDamp());
            check("skinTensionOf", GelPhysics.skinTensionOf(opt(a[13]), opt(a[4])), p.getSkinTension());
        }
    }

    static void taps(Path dir) throws Exception {
        float[] ms = new float[GelTaps.MAX], level = new float[GelTaps.MAX];
        for (String[] r : csv(dir.resolve("plan.csv"))) {
            float x = f(r[0]), v = f(r[1]), hz = f(r[2]), settle = f(r[3]), follow = f(r[4]);
            boolean snapped = r[5].equals("1");
            float kick = f(r[6]), carry = f(r[7]), top = f(r[8]);
            float cx = x, cv = v;
            if (kick != 0f) {
                cx = x * Math.max(0f, Math.min(carry, 1f));
                cv = GelTaps.kicked(cx, v * Math.max(0f, Math.min(carry, 1f)), hz, kick, top);
            }
            Arrays.fill(ms, 0f);
            Arrays.fill(level, 0f);
            int n = GelTaps.plan(cx, cv, hz, settle, follow, snapped, ms, level);
            check("plan n " + String.join(",", r), n, f(r[9]));
            for (int i = 0; i < GelTaps.MAX; i++) {
                check("plan ms" + i, ms[i], f(r[10 + 2 * i]));
                check("plan level" + i, level[i], f(r[11 + 2 * i]));
            }
        }
        for (String[] r : csv(dir.resolve("mix.csv"))) {
            int step = Integer.parseInt(r[0]), size = Integer.parseInt(r[1]);
            String[] t = r[6].split(" ");
            int n = t.length / 2;
            float[] at = new float[n], lv = new float[n];
            for (int i = 0; i < n; i++) { at[i] = f(t[2 * i]); lv[i] = f(t[2 * i + 1]); }
            int[] amps = new int[size];
            for (int i = 0; i < Math.min(3, size); i++) amps[i] = 200 - 60 * i;
            GelTaps.mix(amps, step, n, at, lv, f(r[2]), f(r[3]), f(r[4]), f(r[5]));
            String[] w = r[7].split(" ");
            for (int i = 0; i < size; i++) check("mix amp " + i, amps[i], f(w[i]));
            check("lengthMs", GelTaps.lengthMs(n, at, f(r[2])), f(r[8]));
        }
    }

    static float f(String s) { return Float.parseFloat(s); }
}
