import java.nio.file.Path;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import oleroma.engine.Engine;
import oleroma.engine.GelBody;
import oleroma.engine.GelDrive;
import oleroma.engine.GelFeedback;

/**
 * Runs engine/spec/feedback through the Java bridge (GelFeedback, GelDrive, with GelBody bodies) and
 * checks every value against swipely's own traces. Same tolerance as the Rust tests.
 *   java -Djava.library.path=<dir of libengine_jni> -cp <classes> FeedbackReference <engine/spec>
 */
public final class FeedbackReference {
    public static void main(String[] args) throws Exception {
        Path dir = Path.of(args.length > 0 ? args[0] : "../spec").resolve("feedback");
        if (!Engine.available()) throw new IllegalStateException("library didn't load", Engine.failure());
        List<String[]> frames = TrailReference.csv(dir.resolve("frames.csv"));
        List<String[]> events = TrailReference.csv(dir.resolve("events.csv"));
        List<String[]> drives = TrailReference.csv(dir.resolve("drive.csv"));
        GelFeedback fb = new GelFeedback();
        GelDrive drive = new GelDrive();
        Map<Integer, GelBody> bodies = new HashMap<>();
        // Which body the frame bound and the last frame's, as swipely's snapLevel and snapGain read them.
        GelBody bound = null, shown = null;
        int fr = 0, er = 0, dr = 0;
        float[] sig = new float[GelFeedback.N];
        for (String[] w : TrailReference.ops(dir.resolve("scenes.txt"))) {
            boolean frameRow = false;
            int driveN = -1;
            float[] taken = new float[16];
            switch (w[0]) {
                case "scene": break;
                case "frame": fb.beginFrame(Long.parseLong(w[1])); shown = bound; bound = null; break;
                case "finger": fb.fingerAdd(Long.parseLong(w[1]), f(w[2]), f(w[3])); break;
                case "lift": fb.fingerReset(); break;
                case "row": fb.rowStep(f(w[1]), f(w[2])); break;
                case "dot": fb.setDotX(f(w[1])); break;
                case "make": bodies.put(Integer.parseInt(w[1]), new GelBody()); break;
                case "config": bodies.get(Integer.parseInt(w[1])).configure(f(w[2]), f(w[3])); break;
                case "springs": bodies.get(Integer.parseInt(w[1])).rimSprings(f(w[2]), f(w[3]), f(w[4])); break;
                case "kick": bodies.get(Integer.parseInt(w[1])).kick(f(w[2]), f(w[3]), f(w[4]), f(w[5]), Integer.parseInt(w[6]), w[7].equals("1")); break;
                case "advance": bodies.get(Integer.parseInt(w[1])).advanceTo(fb.getFrameMs()); break;
                case "bind": {
                    GelBody b = bodies.get(Integer.parseInt(w[1]));
                    fb.bind(b);
                    if (bound == null) bound = b;
                    break;
                }
                case "end": fb.endFrame(f(w[1]), f(w[2]), f(w[3]), f(w[4]), f(w[5]), f(w[6])); frameRow = true; break;
                case "sleep": fb.sleep(); bound = null; frameRow = true; break;
                case "dreset": drive.reset(); driveN = 0; break;
                case "dmove": drive.move(f(w[1]), f(w[2]), f(w[3]), Long.parseLong(w[4])); driveN = 0; break;
                case "ddrop": drive.drop(); driveN = 0; break;
                case "dtake": {
                    int size = Integer.parseInt(w[1]);
                    int from = w.length > 2 ? Integer.parseInt(w[2]) : 0;
                    float[] xs = new float[size], ys = new float[size];
                    int k = drive.take(xs, ys, from);
                    for (int i = 0; i < k; i++) { taken[2 * i] = xs[i]; taken[2 * i + 1] = ys[i]; }
                    driveN = k;
                    break;
                }
                default: throw new AssertionError("unknown op " + w[0]);
            }
            if (frameRow) {
                String[] r = frames.get(fr++);
                String at = "frames.csv row " + fr + " ";
                if (Long.parseLong(r[2]) != fb.getFrameMs()) throw new AssertionError(at + "frame_ms");
                if (Long.parseLong(r[4]) != fb.getFrameId()) throw new AssertionError(at + "frame_id");
                GelBody b = bound != null ? bound : shown;
                float level = b == null ? 0f : b.getLevel();
                float gain = b != null && b.getAwake() && b.getKicks() > 0 ? b.getGain() : Float.NaN;
                fb.signals(sig);
                float[] got = new float[7 + GelFeedback.N];
                float[] head = {fb.getDtMs(), fb.getFingerVx(), fb.getFingerVy(), fb.getFingerSpeed(), fb.fingerItems(), level, gain};
                System.arraycopy(head, 0, got, 0, 7);
                System.arraycopy(sig, 0, got, 7, GelFeedback.N);
                TrailReference.check(at + "dt_ms", got[0], f(r[3]));
                for (int c = 1; c < got.length; c++) TrailReference.check(at + "column " + (c + 4), got[c], f(r[c + 4]));
                for (int i = 0; i < fb.eventCount(); i++) {
                    String[] e = events.get(er++);
                    String eat = "events.csv row " + er + " ";
                    if (Integer.parseInt(e[2]) != fb.eventKind(i)) throw new AssertionError(eat + "kind");
                    if (Long.parseLong(e[3]) != fb.eventTimeMs(i)) throw new AssertionError(eat + "time " + fb.eventTimeMs(i));
                    TrailReference.check(eat + "size", fb.eventSize(i), f(e[4]));
                    TrailReference.check(eat + "way", fb.eventWay(i), f(e[5]));
                }
            }
            if (driveN >= 0) {
                String[] r = drives.get(dr++);
                String at = "drive.csv row " + dr + " ";
                if (Long.parseLong(r[4]) != drive.getFrame()) throw new AssertionError(at + "frame");
                if (Integer.parseInt(r[5]) != drive.getPending()) throw new AssertionError(at + "pending");
                if (Integer.parseInt(r[6]) != driveN) throw new AssertionError(at + "n");
                TrailReference.check(at + "vel_x", drive.getVelX(), f(r[2]));
                TrailReference.check(at + "vel_y", drive.getVelY(), f(r[3]));
                for (int i = 0; i < 16; i++) TrailReference.check(at + "value " + i, taken[i], f(r[7 + i]));
            }
        }
        if (fr != frames.size() || er != events.size() || dr != drives.size())
            throw new AssertionError("rows: frames " + fr + "/" + frames.size() + ", events " + er + "/" + events.size() + ", drive " + dr + "/" + drives.size());
        System.out.printf("feedback matches swipely through the bridge: %d of %d values bit for bit%n", TrailReference.exact, TrailReference.values);
    }

    static float f(String s) { return Float.parseFloat(s); }
}
