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
            check(s.setup("{\"on\":true,\"volume\":100,\"fx\":{\"scale\":\"major\"},\"tuning\":{\"repeat\":2,\"gap\":30,\"pitchNote\":69}}"), "a new setup");
            check(Math.abs(s.pitch(GelSound.PICK, 0) - 880f) < 0.01f, "the item's own sound stays");
            int[] v = s.vibration(GelSound.OPEN, GelSound.NO_LOOK, 1f, 30, true, 1, new float[] {100f}, new float[] {1f}, 1f);
            check(v.length * GelSound.VIBRATION_STEP_MS > 100 && v[100 / GelSound.VIBRATION_STEP_MS] > 100, "vibration " + java.util.Arrays.toString(v));
            check(s.vibration(GelSound.PICK, 0, 0f, 30, true, 0, null, null, 0f) == null, "nothing felt");
            check(s.note(0, 3, true) == 200f && s.note(0, 3, false) == -100f, "an item's note " + s.note(0, 3, true));
            check(GelSound.noteName(400f).equals("E4"), GelSound.noteName(400f));
            check(GelSound.scales()[1].equals("Off") && GelSound.tunes()[0].equals("ode_to_joy"), "the scales and tunes");
            check(GelSound.shiftCents() == 600f, "a full shift");
            s.at(0, 3, 42, true, 0, false, 1f, 0f, Float.NaN);
            s.ys(new float[] {300f, 200f, 100f}, 3);
            s.click(GelSound.PICK, 0);
            s.signal(0, 0f);
            s.follow(0f);
            s.event(1, 0f, 1f, 1f);
            s.event(2, -100f, 1f, 1f);
            s.calm();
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
