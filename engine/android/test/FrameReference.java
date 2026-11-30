import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import oleroma.engine.Engine;
import oleroma.engine.GelFrame;

/**
 * Runs engine/spec/frame through the Java bridge (GelFrame) and checks every value against swipely's
 * own, bit for bit: the Lamp, the skin glow's shell and flare, the old settings' conversions,
 * GlowMotion's frames, EngineSleep and AnimQuality.
 *   java -Djava.library.path=<dir of libengine_jni> -cp <classes> FrameReference <engine/spec>
 */
public final class FrameReference {
    static int checked = 0;

    static List<String[]> rows(Path dir, String name) throws Exception {
        List<String> l = Files.readAllLines(dir.resolve(name));
        return l.subList(1, l.size()).stream().map(s -> s.split(",", -1)).toList();
    }

    static void same(String what, float got, String want) {
        float w = Float.parseFloat(want);
        if (Float.floatToIntBits(got) != Float.floatToIntBits(w)) throw new AssertionError(what + ": bridge " + got + ", swipely " + want);
        checked++;
    }

    static void same(String what, long got, String want) {
        if (got != Long.parseLong(want)) throw new AssertionError(what + ": bridge " + got + ", swipely " + want);
        checked++;
    }

    public static void main(String[] args) throws Exception {
        Path dir = Path.of(args.length > 0 ? args[0] : "../spec").resolve("frame");
        if (!Engine.available()) throw new IllegalStateException("library didn't load", Engine.failure());

        float[] l = new float[11];
        for (String[] r : rows(dir, "lamp.csv")) {
            int set = 0;
            int[] v = new int[6];
            for (int k = 0; k < 6; k++) {
                if (r[k].equals("-")) continue;
                set |= 1 << k;
                v[k] = Integer.parseInt(r[k]);
            }
            GelFrame.lamp(set, v[0] == 1, v[1], v[2], v[3], v[4], v[5], l);
            String what = "lamp " + String.join(",", java.util.Arrays.copyOf(r, 6));
            same(what, l[0], r[6]);
            same(what + " colour", Float.floatToRawIntBits(l[1]), r[7]);
            for (int k = 2; k < 11; k++) same(what + " #" + k, l[k], r[6 + k]);
        }

        for (String[] r : rows(dir, "shell.csv")) {
            float cz = f(r[0]), h = f(r[1]), k = f(r[2]), n = f(r[3]);
            String what = "shell " + r[0] + "," + r[1] + "," + r[2] + "," + r[3];
            same(what, GelFrame.way(cz, h, n), r[4]);
            same(what, GelFrame.shellLight(cz, h, k, n), r[5]);
            same(what, GelFrame.shellCover(cz, h, k, n), r[6]);
            same(what, GelFrame.domeCos(cz), r[7]);
        }

        for (String[] r : rows(dir, "fx.csv")) {
            float thickness = f(r[0]), strength = f(r[1]), clarity = f(r[2]), motion = f(r[3]), snap = f(r[4]);
            float flare = GelFrame.flare(r[5].equals("1"), f(r[6]));
            String what = "fx " + String.join(",", java.util.Arrays.copyOf(r, 7));
            same(what, GelFrame.tau(clarity), r[7]);
            same(what + " animated", GelFrame.animated(motion, snap, flare) ? 1 : 0, r[9]);
            same(what, GelFrame.gain(strength, motion, snap, flare), r[10]);
            same(what, GelFrame.thicknessNow(thickness, motion, flare), r[11]);
            same(what, flare, r[12]);
        }

        for (String[] r : rows(dir, "convert.csv")) {
            int a = i(r[1]), b = i(r[2]), c = i(r[3]), d = i(r[4]);
            int got = switch (r[0]) {
                case "thicknessOf" -> GelFrame.thicknessOf(a, b);
                case "clarityOf" -> GelFrame.clarityOf(a == 1, b);
                case "glowOf" -> GelFrame.glowOf(a, b, c, d);
                case "falloffOf" -> GelFrame.falloffOf(a, b);
                case "thicknessStep" -> GelFrame.thicknessStep(a);
                case "pctOf" -> GelFrame.pctOf(a);
                default -> throw new IllegalArgumentException(r[0]);
            };
            same(String.join(",", r), got, r[5]);
        }

        try (GelFrame g = new GelFrame()) {
            for (String[] r : rows(dir, "motion.csv")) {
                g.glowFrame(Long.parseLong(r[0]), f(r[1]), f(r[2]), Long.parseLong(r[3]));
                String what = "motion " + r[0];
                same(what, g.dt(), r[4]);
                same(what, g.frameId(), r[5]);
                same(what, g.switches(), r[6]);
                same(what, g.x(), r[7]);
                same(what, g.y(), r[8]);
                same(what, g.now(), r[9]);
            }
        }

        try (GelFrame g = new GelFrame()) {
            for (String[] r : rows(dir, "sleep.csv")) {
                String what = "sleep " + String.join(",", r);
                String out;
                switch (r[0]) {
                    case "energy":
                        same(what, GelFrame.energy(f(r[1]), f(r[2]), f(r[3]), f(r[4]), r[5].equals("1")), r[6]);
                        continue;
                    case "frame": out = "" + g.sleepFrame(l(r[1]), l(r[2]), r[3].equals("1"), f(r[4]), r[5].equals("1")); break;
                    case "input": g.input(l(r[1])); out = "-"; break;
                    case "moved": out = g.moved(f(r[1]), f(r[2]), f(r[3])) ? "1" : "0"; break;
                    case "skip": g.skip(l(r[1])); out = "-"; break;
                    case "resumes": out = g.resumes(l(r[1])) ? "1" : "0"; break;
                    case "reset": g.sleepReset(); out = "-"; break;
                    default: throw new IllegalArgumentException(r[0]);
                }
                if (!out.equals(r[6])) throw new AssertionError(what + ": bridge " + out);
                same(what + " state", g.sleepState(), r[7]);
                same(what + " level", g.level(), r[8]);
            }
        }

        try (GelFrame g = new GelFrame()) {
            for (String[] r : rows(dir, "quality.csv")) {
                int mode = switch (r[0]) {
                    case "battery" -> GelFrame.BATTERY;
                    case "balanced" -> GelFrame.BALANCED;
                    case "smooth" -> GelFrame.SMOOTH;
                    case "custom" -> GelFrame.CUSTOM;
                    default -> -1;
                };
                g.quality(mode, i(r[1]), i(r[2]), i(r[3]), i(r[4]));
                String what = "quality " + String.join(",", java.util.Arrays.copyOf(r, 5));
                same(what, g.fpsCap(), r[5]);
                same(what, g.liquidHz(), r[6]);
                same(what, g.sparkles(), r[7]);
                same(what, g.liquidCells(), r[8]);
                same(what, g.rimLobes(), r[9]);
                same(what, g.liquidRim() ? 1 : 0, r[10]);
                same(what, g.idleFps(), r[11]);
                same(what, g.idlePeriodMs(), r[12]);
                same(what, g.liquidStepMs(), r[13]);
                same(what, g.framePeriodMs(), r[14]);
            }
        }
        System.out.println("GelFrame (" + (Engine.fastCalls() ? "critical" : "plain") + " natives): " + checked + " values bit for bit");
    }

    static float f(String s) { return Float.parseFloat(s); }
    static int i(String s) { return Integer.parseInt(s); }
    static long l(String s) { return Long.parseLong(s); }
}
