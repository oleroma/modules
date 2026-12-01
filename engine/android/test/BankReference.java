import java.nio.file.Files;
import java.nio.file.Path;
import oleroma.engine.GelBank;
import oleroma.engine.GelBody;
import oleroma.engine.GelMixer;

/**
 * Sound bank v2 through the Java bridge: the v1 presets carry over to the same v2 bank as the Rust
 * tests expect (engine/spec/sound/v2), and a bank plays: the click on its moments only, every
 * source sounding, nothing out of range.
 *   java -Djava.library.path=<dir of libengine_jni> -cp <classes> BankReference <engine/spec>
 */
public final class BankReference {
    /** {@code s} without the white space outside its strings. */
    static String compact(String s) {
        StringBuilder b = new StringBuilder();
        boolean in = false;
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            if (in) {
                b.append(c);
                if (c == '\\') b.append(s.charAt(++i));
                else if (c == '"') in = false;
            } else if (c == '"') {
                in = true;
                b.append(c);
            } else if (!Character.isWhitespace(c)) {
                b.append(c);
            }
        }
        return b.toString();
    }

    static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }

    public static void main(String[] args) throws Exception {
        Path dir = Path.of(args[0], "sound", "v2");
        String v1 = Files.readString(dir.resolve("presets-v1.json"));
        String want = compact(Files.readString(dir.resolve("presets-v2.json")));
        check(want.equals(GelBank.carry(v1, true, true, true)), "carry-over differs from presets-v2.json");
        check(want.equals(GelBank.normal(v1)), "a v1 bank read as v2 differs from presets-v2.json");
        check(want.equals(GelBank.normal(want)), "v2 does not write back as it was read");
        check(GelBank.normal("{nope") == null, "junk read as a bank");
        check(compact(Files.readString(dir.resolve("presets.json"))).equals(GelBank.presets()), "presets differ from presets.json");

        String bank = "{\"v\":2,\"sounds\":["
            + "{\"id\":\"click\",\"source\":{\"kind\":\"synth\",\"instrument\":\"click\"},\"level\":100,\"strike\":[\"pick\",\"run\"]},"
            + "{\"id\":\"m\",\"source\":{\"kind\":\"modes\"},\"level\":80,\"strike\":[\"snap\"],\"env\":{\"a\":5,\"d\":300,\"s\":0,\"r\":100}},"
            + "{\"id\":\"l\",\"source\":{\"kind\":\"liquid\"},\"level\":60,\"hold\":{\"d\":\"eddies\",\"at\":10},\"env\":{\"a\":20,\"d\":0,\"s\":80,\"r\":100}},"
            + "{\"id\":\"p\",\"source\":{\"kind\":\"particles\"},\"level\":60,\"strike\":[\"flash\"]}]}";
        try (GelBank m = new GelBank(192); GelBody body = new GelBody()) {
            check(m.bank(bank), "bank refused");
            check(!m.bank("[]"), "junk taken as a bank");
            m.settings(6, 0.5f, 0.5f, 0.8f, 0.37f, 160f);
            m.putInt(GelMixer.INSTRUMENT, 0);
            m.put(GelMixer.HZ, 1800f);
            m.put(GelMixer.LEVEL, 0.3f);
            m.put(GelMixer.SHARP, 0.65f);
            m.putInt(GelMixer.RING, 13);
            m.putInt(GelMixer.SEED, 3);
            m.put(GelMixer.RELEASE_MS, 80f);
            m.put(GelMixer.KICK, 1f);
            m.put(GelMixer.VISCOSITY, 0.37f);
            m.put(GelMixer.SETTLE_MS, 160f);
            check(m.click(GelBank.PICK) >= 0, "the click did not play on pick");
            check(m.click(GelBank.OPEN) < 0, "the click played on open");
            body.configure(5f, 400f);
            body.kick(1f, 2f, 0f, 4f, 4, true);
            m.event(1, 0f, 2f, 1f);
            float[] out = new float[2 * m.block];
            double energy = 0;
            for (int k = 0; k < 500; k++) {
                body.advanceTo(k * 4L);
                m.modes(body);
                m.churn(0.6f, 0.3f);
                m.liquid(0.5f, 0.4f, 0f);
                if (k % 10 == 0) m.event(4, 0f, 0.8f, 0f);
                m.render(1f);
                m.out(out);
                for (float x : out) {
                    check(Float.isFinite(x) && Math.abs(x) <= 0.9001f, "sample out of range: " + x);
                    energy += x * x;
                }
            }
            check(energy > 1e-2, "silent: " + energy);
        }
        System.out.println("BankReference: ok");
    }
}
