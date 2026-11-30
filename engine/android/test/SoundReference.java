import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.zip.CRC32;
import oleroma.engine.Engine;
import oleroma.engine.GelMixer;

/**
 * Runs engine/spec/sound's mixer scenes through the Java bridge and checks every mixed block against
 * swipely's own (its CRC over every sample, and its first and last samples), bit for bit, and
 * the offline notes (GelMixer.renderOffline) the same way.
 *   java -Djava.library.path=<dir of libengine_jni> -cp <classes> SoundReference <engine/spec>
 */
public final class SoundReference {
    static final List<String> SIGNALS = List.of("kick", "size", "place", "viscosity", "damping", "tension", "stir", "flow", "eddies",
        "shear", "swing", "rim", "finger", "wobble", "env_pick", "env_open", "env_run", "env_snap", "env_landing", "env_rim",
        "env_flash", "env_wall");
    static final List<String> PARAMS = List.of("level", "pitch", "brightness", "decay", "hold", "pan", "reverb");
    static final List<String> STATES = List.of("shear", "eddies", "flow", "stir", "wobble", "fast");
    static final List<String> EVENTS = List.of("pick", "open", "run", "snap", "landing", "rim", "flash", "wall", "bubble");
    static final List<String> INSTRUMENTS = List.of("ratchet", "sine", "triangle", "square", "saw", "noise", "pluck", "wood", "bell",
        "glass", "soft");
    static final List<String> CURVES = List.of("lin", "late", "early", "bell");
    static final List<String> KEYS = List.of("instrument", "hz", "level", "pan", "sharp", "ring", "body", "delayMs", "vary", "seed",
        "attackMs", "hold", "releaseMs", "glideFromHz", "glideMs", "wobDepth", "wobHz", "wobSettleMs", "wobOvershoot", "wobSquash",
        "wobRingMs", "wobAlone", "reverb", "ringK", "bodyK", "source", "kick", "size", "place", "viscosity", "settleMs", "liquidHold");
    static final List<String> INT_KEYS = List.of("instrument", "ring", "seed", "wobAlone", "source");
    // Patch's defaults, in KEYS' order (ints as their values).
    static final float[] DEFAULTS = {0, 1000f, 0.5f, 0f, 0.65f, 13, 0.35f, 0f, 0f, 1, 0f, 0f, 150f, 0f, 0f, 0f, 5f, 160f, 0f, 0f, 0f, 0,
        0f, 1f, 1f, -2, 1f, 0f, 0f, 0.37f, 160f, 0f};

    static int at(List<String> l, String s) {
        int i = l.indexOf(s);
        if (i < 0) throw new IllegalArgumentException("unknown name " + s);
        return i;
    }

    static int trigger(String s) {
        if (s.endsWith("_on")) return 15 + at(STATES, s.substring(0, s.length() - 3));
        if (s.endsWith("_off")) return 21 + at(STATES, s.substring(0, s.length() - 4));
        if (STATES.contains(s)) return 9 + STATES.indexOf(s);
        return at(EVENTS, s);
    }

    static int[] effect(String[] w, int from) {
        return new int[] {at(SIGNALS, w[from]), at(PARAMS, w[from + 1]), Integer.parseInt(w[from + 2]),
            w.length > from + 3 ? at(CURVES, w[from + 3]) : 0, w.length > from + 4 ? Integer.parseInt(w[from + 4]) : 0,
            w.length > from + 5 ? Integer.parseInt(w[from + 5]) : 250};
    }

    static long crc(float[] xs, int n) {
        CRC32 c = new CRC32();
        byte[] b = new byte[4];
        for (int i = 0; i < n; i++) {
            int v = Float.floatToRawIntBits(xs[i]);
            b[0] = (byte) v; b[1] = (byte) (v >> 8); b[2] = (byte) (v >> 16); b[3] = (byte) (v >> 24);
            c.update(b);
        }
        return c.getValue();
    }

    public static void main(String[] args) throws Exception {
        Path dir = Path.of(args.length > 0 ? args[0] : "../spec").resolve("sound");
        if (!Engine.available()) throw new IllegalStateException("library didn't load", Engine.failure());
        List<String> rows = Files.readAllLines(dir.resolve("blocks.csv"));
        List<String> notes = Files.readAllLines(dir.resolve("offline.csv"));
        int notesAt = 1;
        int r = 1, blocks = 0, n = 0;
        GelMixer m = null;
        float[] out = null;
        List<int[]> click = new ArrayList<>();
        List<int[]> sounds = new ArrayList<>();
        List<List<int[]>> soundFx = new ArrayList<>();
        String scene = "";
        for (String raw : Files.readAllLines(dir.resolve("scenes.txt"))) {
            String line = raw.split("#", 2)[0].trim();
            if (line.isEmpty()) continue;
            String[] w = line.split("\\s+");
            switch (w[0]) {
                case "scene":
                    if (m != null) m.close();
                    m = new GelMixer(w.length > 2 ? Integer.parseInt(w[2]) : 192);
                    out = new float[2 * m.block];
                    scene = w[1];
                    click.clear(); sounds.clear(); soundFx.clear();
                    n = 0;
                    break;
                case "settings":
                    m.settings(Integer.parseInt(w[1]), f(w[2]), f(w[3]), f(w[4]), f(w[5]), f(w[6]));
                    break;
                case "click": click.add(effect(w, 1)); break;
                case "sound": {
                    int[] s = {w[18].equals("1") ? 1 : 0, trigger(w[1]), at(INSTRUMENTS, w[2]), i(w[3]), i(w[4]), i(w[5]), i(w[6]), i(w[7]),
                        i(w[8]), i(w[9]), i(w[10]), i(w[11]), i(w[12]), i(w[13]), w[14].equals("1") ? 1 : 0, i(w[15]), i(w[16]), i(w[17])};
                    sounds.add(s);
                    soundFx.add(new ArrayList<>());
                    break;
                }
                case "fx": soundFx.get(soundFx.size() - 1).add(effect(w, 1)); break;
                case "bank": {
                    List<Integer> d = new ArrayList<>();
                    d.add(click.size());
                    for (int[] e : click) for (int x : e) d.add(x);
                    d.add(sounds.size());
                    for (int k = 0; k < sounds.size(); k++) {
                        for (int x : sounds.get(k)) d.add(x);
                        d.add(soundFx.get(k).size());
                        for (int[] e : soundFx.get(k)) for (int x : e) d.add(x);
                    }
                    if (!m.bank(d.stream().mapToInt(Integer::intValue).toArray())) throw new AssertionError("bank refused");
                    break;
                }
                case "note": {
                    for (int k = 0; k < KEYS.size(); k++) {
                        if (INT_KEYS.contains(KEYS.get(k))) m.putInt(k, (int) DEFAULTS[k]); else m.put(k, DEFAULTS[k]);
                    }
                    for (int k = 1; k < w.length; k++) {
                        String[] kv = w[k].split("=");
                        int slot = at(KEYS, kv[0]);
                        if (INT_KEYS.contains(kv[0])) m.putInt(slot, Integer.parseInt(kv[1])); else m.put(slot, f(kv[1]));
                    }
                    m.start();
                    break;
                }
                case "event": m.event(i(w[1]), f(w[2]), f(w[3]), f(w[4])); break;
                case "pulse": m.pulse(i(w[1]), f(w[2]), f(w[3])); break;
                case "follow": {
                    float[] sig = new float[20];
                    for (int k = 0; k < 20; k++) sig[k] = f(w[2 + k]);
                    m.follow(sig, f(w[1]));
                    break;
                }
                case "liquid": m.liquid(f(w[1]), f(w[2]), f(w[3])); break;
                case "churn": m.churn(f(w[1]), f(w[2])); break;
                case "release": m.releaseHeld(); break;
                case "reset": m.reset(); break;
                case "render": {
                    int count = i(w[1]);
                    float fk = w.length > 2 ? f(w[2]) : 1f;
                    for (int c = 0; c < count; c++) {
                        boolean any = m.render(fk);
                        m.out(out);
                        n++;
                        String[] e = rows.get(r++).split(",");
                        if (!e[0].equals(scene) || Integer.parseInt(e[1]) != n) throw new AssertionError(scene + " block " + n + " is " + e[0] + " " + e[1]);
                        int b = m.block;
                        if ((any ? 1 : 0) != i(e[2])) throw new AssertionError(scene + " block " + n + ": sounding " + any);
                        if (crc(out, 2 * b) != Long.parseLong(e[3]))
                            throw new AssertionError(scene + " block " + n + ": samples differ (first " + out[0] + ", swipely " + e[4] + ")");
                        float[] got = {out[0], out[1], out[b], out[2 * b - 1]};
                        for (int k = 0; k < 4; k++) {
                            if (Float.floatToIntBits(got[k]) != Float.floatToIntBits(f(e[4 + k])))
                                throw new AssertionError(scene + " block " + n + " sample " + k + ": bridge " + got[k] + ", swipely " + e[4 + k]);
                        }
                        blocks++;
                    }
                    break;
                }
                case "offline": {
                    float[] p = new float[GelMixer.SLOTS];
                    for (int k = 0; k < KEYS.size(); k++) p[k] = INT_KEYS.contains(KEYS.get(k)) ? Float.intBitsToFloat((int) DEFAULTS[k]) : DEFAULTS[k];
                    for (int k = 2; k < w.length; k++) {
                        String[] kv = w[k].split("=");
                        int slot = at(KEYS, kv[0]);
                        p[slot] = INT_KEYS.contains(kv[0]) ? Float.intBitsToFloat(Integer.parseInt(kv[1])) : f(kv[1]);
                    }
                    float[] o = GelMixer.renderOffline(p, f(w[1]));
                    String[] e = notes.get(notesAt++).split(",");
                    if (o.length != i(e[2]) || crc(o, o.length) != Long.parseLong(e[3]))
                        throw new AssertionError("offline note " + notesAt + ": samples differ");
                    float[] got = {o[0], o[o.length / 4], o[o.length / 2], o[o.length - 1], GelMixer.lengthMs(p)};
                    for (int k = 0; k < 5; k++) {
                        if (Float.floatToIntBits(got[k]) != Float.floatToIntBits(f(e[4 + k])))
                            throw new AssertionError("offline note " + notesAt + " value " + k + ": bridge " + got[k] + ", swipely " + e[4 + k]);
                    }
                    break;
                }
                default: throw new IllegalArgumentException("unknown op: " + line);
            }
        }
        if (m != null) m.close();
        if (r != rows.size()) throw new AssertionError("blocks left unchecked: " + (rows.size() - r));
        if (notesAt != notes.size()) throw new AssertionError("offline notes left unchecked: " + (notes.size() - notesAt));
        System.out.println("GelMixer (" + (Engine.fastCalls() ? "critical" : "plain") + " natives): " + blocks
            + " blocks and " + (notesAt - 1) + " offline notes bit for bit, every sample");
    }

    static float f(String s) { return Float.parseFloat(s); }
    static int i(String s) { return Integer.parseInt(s); }
}
