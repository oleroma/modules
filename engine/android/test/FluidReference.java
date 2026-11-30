import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.zip.CRC32;
import oleroma.engine.Engine;
import oleroma.engine.GelFluid;

/**
 * Runs engine/spec/fluid's scenes through the Java bridge, the code apps call, and checks each step's
 * values and each map against swipely's own: every value bit for bit, every map's CRC.
 *   java -Djava.library.path=<dir of libengine_jni> -cp <classes> FluidReference <engine/spec>
 */
public final class FluidReference {
    static int values, exact, maps;

    static final Map<String, Integer> LOOK = Map.ofEntries(
        Map.entry("density", 0), Map.entry("brightness", 1), Map.entry("size", 2), Map.entry("twinkle", 3), Map.entry("ink", 4),
        Map.entry("inkPour", 5), Map.entry("inkDiffusion", 6), Map.entry("flakeGloss", 7), Map.entry("flakeReflect", 8),
        Map.entry("flakeGlow", 9), Map.entry("halfX", 10), Map.entry("halfY", 11), Map.entry("halfZ", 12), Map.entry("pearl", 13),
        Map.entry("surfaceFromLiquid", 14), Map.entry("compress", 15), Map.entry("seeThrough", 16), Map.entry("cloud", 20));
    static final Map<String, Integer> FLAGS = Map.of("depthGlow", GelFluid.DEPTH_GLOW, "flowGlow", GelFluid.FLOW_GLOW,
        "flowClear", GelFluid.FLOW_CLEAR);
    static final Map<String, Integer> MOTION = Map.of("slosh", 0, "settleMs", 1, "curve", 2, "inertiaMs", 3, "drift", 4,
        "turbulence", 5, "finer", 6, "drive", 7, "squash", 8);

    public static void main(String[] args) throws Exception {
        Path dir = Path.of(args.length > 0 ? args[0] : "../spec").resolve("fluid");
        if (!Engine.available()) throw new IllegalStateException("library didn't load", Engine.failure());
        List<String[]> steps = csv(dir.resolve("steps.csv")), mapRows = csv(dir.resolve("maps.csv"));
        int sr = 0, mr = 0, n = 0, parts = 0, ticks = 0;
        String scene = null;
        GelFluid g = null;
        int[][] px = fresh();
        for (String raw : Files.readAllLines(dir.resolve("scenes.txt"))) {
            String line = raw.split("#", 2)[0].trim();
            if (line.isEmpty()) continue;
            String[] w = line.split("\\s+");
            switch (w[0]) {
                case "scene":
                    if (g != null) g.close();
                    g = new GelFluid();
                    scene = w[1];
                    n = parts = ticks = 0;
                    px = fresh();
                    break;
                case "look":
                    for (int k = 1; k < w.length; k++) {
                        String[] kv = w[k].split("=", 2);
                        if (LOOK.containsKey(kv[0])) g.put(GelFluid.LOOK + LOOK.get(kv[0]), f(kv[1]));
                        else if (FLAGS.containsKey(kv[0])) g.putBool(FLAGS.get(kv[0]), kv[1].equals("1"));
                        else if (MOTION.containsKey(kv[0])) g.put(GelFluid.MOTION + MOTION.get(kv[0]), f(kv[1]));
                        else throw new IllegalArgumentException("look " + kv[0]);
                    }
                    break;
                case "dot":
                    g.put(GelFluid.CX, f(w[1]));
                    g.put(GelFluid.CY, f(w[2]));
                    g.put(GelFluid.R, f(w[3]));
                    g.putInt(GelFluid.SHAPE, Integer.parseInt(w[4]));
                    g.put(GelFluid.SQUASH, f(w[5]));
                    g.put(GelFluid.ANGLE, f(w[6]));
                    break;
                case "part":
                    for (int k = 0; k < 6; k++) g.put(GelFluid.PARTS + 6 * parts + k, f(w[1 + k]));
                    g.putInt(GelFluid.PART_N, ++parts);
                    break;
                case "noparts": parts = 0; g.putInt(GelFluid.PART_N, 0); break;
                case "colors":
                    g.putInt(GelFluid.BASE_COLOR, (int) Long.parseLong(w[1], 16));
                    g.putInt(GelFluid.INK_COLOR, (int) Long.parseLong(w[2], 16));
                    break;
                case "sparkles": g.put(GelFluid.SPARKLES, f(w[1])); break;
                case "finger":
                    g.put(GelFluid.FINGER_X, f(w[1]));
                    g.put(GelFluid.FINGER_Y, f(w[2]));
                    g.put(GelFluid.FINGER_VX, f(w[3]));
                    g.put(GelFluid.FINGER_VY, f(w[4]));
                    break;
                case "nofinger":
                    g.put(GelFluid.FINGER_X, Float.NaN);
                    g.put(GelFluid.FINGER_Y, Float.NaN);
                    g.put(GelFluid.FINGER_VX, 0f);
                    g.put(GelFluid.FINGER_VY, 0f);
                    break;
                case "body": g.put(GelFluid.BODY_VX, f(w[1])); g.put(GelFluid.BODY_VY, f(w[2])); break;
                case "tick":
                    g.put(GelFluid.TICK_AX + ticks, f(w[1]));
                    g.put(GelFluid.TICK_AY + ticks, f(w[2]));
                    g.putInt(GelFluid.TICK_N, ++ticks);
                    break;
                case "drift":
                    g.put(GelFluid.DRIFT_X, f(w[1]));
                    g.put(GelFluid.DRIFT_Y, f(w[2]));
                    g.put(GelFluid.DRIFT_WAY, f(w[3]));
                    break;
                case "cells": g.putInt(GelFluid.CELLS, Integer.parseInt(w[1])); break;
                case "rim": for (int k = 0; k < 4; k++) g.put(GelFluid.RIM + k, f(w[1 + k])); break;
                case "push": g.putBool(GelFluid.WANT_PUSH, w[1].equals("1")); break;
                case "fresh": g.putBool(GelFluid.FRESH, true); break;
                case "forget": g.putBool(GelFluid.FORGET, true); break;
                case "dt": g.put(GelFluid.DT, f(w[1])); break;
                case "slow": g.put(GelFluid.SLOW, f(w[1])); break;
                case "step": {
                    int count = w.length > 1 ? Integer.parseInt(w[1]) : 1;
                    for (int c = 0; c < count; c++) {
                        g.step();
                        n++;
                        ticks = 0;
                        g.putInt(GelFluid.TICK_N, 0);
                        g.putBool(GelFluid.FRESH, false);
                        g.putBool(GelFluid.FORGET, false);
                        int wide = g.outInt(GelFluid.OUT_CELLS) + 2;
                        for (int m = 0; m < 4; m++) {
                            if (g.drawn(m)) g.map(m, px[m], m == GelFluid.GLINTS ? px[m].length : wide * wide);
                        }
                        String[] e = steps.get(sr++);
                        String at = scene + " step " + n + " ";
                        if (!e[0].equals(scene) || Integer.parseInt(e[1]) != n) throw new AssertionError(at + "is swipely's " + e[0] + " " + e[1]);
                        for (int k = 0; k < 17; k++) check(at + "column " + k, g.out(GelFluid.INK_UNREST + k), f(e[2 + k]));
                        check(at + "cells", g.outInt(GelFluid.OUT_CELLS), f(e[19]));
                        String drawn = "";
                        for (int m = 0; m < 4; m++) drawn += g.drawn(m) ? "1" : "0";
                        if (!drawn.equals(e[20])) throw new AssertionError(at + "drawn " + drawn + ", swipely " + e[20]);
                        check(at + "glints", g.outInt(GelFluid.GLINT_N), f(e[21]));
                        check(at + "walls", g.outInt(GelFluid.WALL_N), f(e[22]));
                        for (int k = 0; k < 2 * GelFluid.EVENTS_MAX; k++) {
                            check(at + "glint event " + k, g.out(GelFluid.GLINT_EV + k), f(e[23 + k]));
                            check(at + "wall event " + k, g.out(GelFluid.WALL_EV + k), f(e[35 + k]));
                        }
                        check(at + "sparkles", g.sparkleCount(), f(e[47]));
                    }
                    break;
                }
                case "maps": {
                    String[] names = {"glints", "height", "liquid", "ink"};
                    for (int m = 0; m < 4; m++) {
                        String[] e = mapRows.get(mr++);
                        String at = scene + " " + names[m] + " map at step " + n;
                        if (!e[0].equals(scene) || !e[2].equals(names[m])) throw new AssertionError(at + " is swipely's " + e[0] + " " + e[2]);
                        ByteBuffer b = ByteBuffer.allocate(4 * px[m].length).order(ByteOrder.LITTLE_ENDIAN);
                        b.asIntBuffer().put(px[m]);
                        CRC32 crc = new CRC32();
                        crc.update(b.array());
                        long[] sums = new long[4];
                        int nonzero = 0;
                        for (int p : px[m]) {
                            if (p != 0) nonzero++;
                            for (int c = 0; c < 4; c++) sums[c] += (p >>> (24 - 8 * c)) & 0xFF;
                        }
                        String got = crc.getValue() + "," + nonzero + "," + sums[0] + "," + sums[1] + "," + sums[2] + "," + sums[3];
                        String want = String.join(",", Arrays.copyOfRange(e, 3, 9));
                        if (!got.equals(want)) throw new AssertionError(at + ": bridge " + got + ", swipely " + want);
                        maps++;
                    }
                    break;
                }
                default: throw new IllegalArgumentException("unknown op: " + line);
            }
        }
        if (g != null) g.close();
        if (sr != steps.size() || mr != mapRows.size()) throw new AssertionError("ran " + sr + " steps and " + mr + " maps, swipely " + steps.size() + " and " + mapRows.size());
        System.out.printf("liquid matches swipely through the bridge: %d of %d values bit for bit, %d maps alike%n", exact, values, maps);
        if (exact != values) throw new AssertionError("not bit for bit");
    }

    static int[][] fresh() {
        int[][] px = new int[4][];
        px[GelFluid.GLINTS] = new int[GelFluid.G * GelFluid.G];
        for (int m = 1; m < 4; m++) px[m] = new int[GelFluid.MAX_W * GelFluid.MAX_W];
        return px;
    }

    static void check(String what, float got, float want) {
        values++;
        if (Float.floatToIntBits(got) == Float.floatToIntBits(want) || got == want) exact++;
        else throw new AssertionError(what + ": bridge " + got + ", swipely " + want);
    }

    static List<String[]> csv(Path file) throws Exception {
        List<String> lines = Files.readAllLines(file);
        List<String[]> out = new ArrayList<>();
        for (String l : lines.subList(1, lines.size())) out.add(l.split(",", -1));
        return out;
    }

    static float f(String s) { return Float.parseFloat(s); }
}
