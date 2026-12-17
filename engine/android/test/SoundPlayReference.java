import oleroma.engine.GelSound;

/** The app's sound through GelSound: settings in as JSON, a click's shape and graph back. */
public class SoundPlayReference {
    public static void main(String[] a) {
        try (GelSound s = new GelSound()) {
            check(!s.setup("not json"), "a setup that isn't JSON is refused");
            check(s.setup("{\"on\":true,\"volume\":100,\"tuning\":{\"repeat\":2,\"gap\":30,\"pitchNote\":69}}"), "setup");
            s.look(0, "{\"tuning\":{\"pitchNote\":81}}");
            float[] p = s.pulses(GelSound.OPEN, GelSound.NO_LOOK);
            check(p.length == 6 && p[0] == 2f && p[1] == 30f && p[5] == 1f, "pulses " + java.util.Arrays.toString(p));
            check(Math.abs(s.pitch(GelSound.PICK, GelSound.NO_LOOK) - 440f) < 0.01f, "pitch " + s.pitch(GelSound.PICK, GelSound.NO_LOOK));
            short[] w = s.wave(GelSound.PICK, GelSound.NO_LOOK);
            int peak = 0;
            for (short v : w) peak = Math.max(peak, Math.abs(v));
            check(peak == 24_000, "graph peak " + peak);
            s.at(0, 3, 42, true, 0, false, 1f, 0f, Float.NaN);
            s.ys(new float[] {300f, 200f, 100f}, 3);
            s.click(GelSound.PICK, 0);
            s.signal(0, 0f);
            s.follow(0f);
            s.event(1, 0f, 1f, 1f);
            s.releaseHeld();
            s.preview(GelSound.RUN, 0);
            check(s.audition("{\"trigger\":\"snap\"}", -1, 0.7f, 1.5f, false), "audition");
            check(!s.audition("{}", -1, 0.7f, 1.5f, false), "not a sound");
            check(Math.abs(s.pitch(GelSound.PICK, 0) - 880f) < 0.01f, "the item's own pitch");
            s.status();
            check(s.info(GelSound.OPEN_NOW) == 0f, "no stream off the phone");
        }
        System.out.println("sound: the app's settings, click, vibration and graph through GelSound");
    }

    static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }
}
