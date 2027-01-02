import oleroma.engine.Engine;
import oleroma.engine.GelChip;
import oleroma.engine.GelDot;
import oleroma.engine.GelFluid;
import oleroma.engine.GelMenu;
import oleroma.engine.GelPhysics;
import oleroma.engine.GelSound;
import oleroma.engine.GelTrail;

/**
 * The goo dot whole, through the Java bridge, its liquid on the processor: a swipe along a row moves
 * the liquid on its own thread, it rests once nothing moves, and it closes in any order.
 *   java -Djava.library.path=<dir of libengine_jni> -cp <classes> DotReference
 */
public final class DotReference {
    static final float NONE = Float.NaN;
    static final float[] XS = {100f, 160f, 220f, 280f}, YS = {50f, 50f, 50f, 50f}, RS = {20f, 20f, 20f, 20f};

    public static void main(String[] args) throws Exception {
        if (!Engine.available()) throw new IllegalStateException("library didn't load", Engine.failure());
        float[] vals = GelChip.appValues("swipely", new String[0], new float[0]);
        GelFluid liquid = new GelFluid();
        GelDot dot = new GelDot(liquid);
        try (GelTrail trail = new GelTrail(); GelSound sound = new GelSound()) {
            check(dot.values(vals), "the settings taken");
            check(!dot.values(new float[3]), "other numbers refused");
            dot.power(GelDot.NORMAL, 120);
            boolean refused = false;
            try { new GelDot(liquid).close(); } catch (IllegalStateException e) { refused = true; }
            check(refused, "one dot a liquid");

            GelPhysics physics = GelPhysics.ofEngine(vals, null, null, null, null, null, null, null, null, null, null, null, null, null, null);
            long now = System.nanoTime() / 1_000_000;
            check(dot.next(false) == -1f, "nothing shown: no frame due");
            // A swipe over the row, an item every 15 frames.
            float energy = 0f, most = 0f;
            for (int k = 0; k < 60; k++, now += 8) {
                float x = 100f + 4f * k;
                dot.finger(now, x, 150f);
                frame(dot, trail, sound, Math.min(k / 15, 3), now, physics, x);
                energy = Math.max(energy, dot.energy());
                most = Math.max(most, Math.abs(dot.flowX()));
                Thread.sleep(2);
            }
            check(dot.steps() > 10, "its liquid stepped: " + dot.steps());
            check(energy > 0f && most > 0f, "stirred: " + energy + ", flowing: " + most);
            check(dot.state() == GelDot.AWAKE && dot.next(false) >= 0f, "awake, another frame due");
            check(trail.getX() > 250f && trail.getR() > 10f, "on the last item");
            check(Math.abs(dot.items() - 500f / 60f) < 1f, "the finger's speed: " + dot.items());

            // Its frames' record: nothing yet of a run this short, then kept once it is long enough.
            check(dot.record() == null && dot.recordLine().equals("Record –"), "no record: " + dot.recordLine());
            // (A swipe is one, the second it rested in the middle too.)
            for (int k = 0; k < 150; k++) {
                dot.work(2f, 20f);
                now += k == 75 ? 1000 : 20;
                dot.begin(now);
            }
            check(dot.governorLine().startsWith("GovN ") && dot.frameLine().startsWith("50 fps"), dot.governorLine() + ", " + dot.frameLine());
            dot.gone(sound);
            String csv = dot.record();
            check(csv != null && csv.startsWith("t_ms,gap_ms,") && csv.contains(",1000.00,") && dot.record() == null, "the record, once");
            check(dot.recordSummary().startsWith("Last kept run: 150 frames"), dot.recordSummary());

            // A liquid started afresh and left alone rests: no frame is due and it isn't stepped.
            dot.lift();
            dot.gone(sound);
            check(dot.next(false) == -1f, "gone: no frame due");
            check(Engine.restart(), "restarted");
            trail.reset();
            now += 1000;
            int asleep = -1;
            for (int k = 0; k < 200 && asleep < 0; k++, now += 33) {
                frame(dot, trail, sound, 3, now, physics, NONE);
                if (dot.next(false) < 0f) asleep = k;
                Thread.sleep(dot.state() == GelDot.AWAKE ? 12 : 0);
            }
            check(asleep >= 0 && dot.state() == GelDot.ASLEEP, "asleep");
            // (Its last step may still be under way.)
            Thread.sleep(50);
            frame(dot, trail, sound, 3, now += 16, physics, NONE);
            int steps = dot.steps();
            Thread.sleep(20);
            frame(dot, trail, sound, 3, now += 16, physics, NONE);
            check(dot.steps() == steps, "not stepped while it sleeps");
            check(dot.next(true) >= 0f, "something else moving still gets its frames");

            // Over a grid, then the menu goes.
            trail.reset();
            dot.begin(now += 16);
            trail.stepOver(0, 50f, 50f, 60f, now, physics, NONE, NONE, dot.rimLobes());
            dot.begin(now += 16);
            trail.stepOver(4, 50f, 110f, 60f, now, physics, NONE, NONE, dot.rimLobes());
            trail.placeOver(20f, 1f);
            check(Math.abs(trail.getAngle() - Math.PI / 2) < 1e-3, "thrown down");
            check(dot.show(trail, GelMenu.SQUIRCLE, NONE, NONE, 0f, 0f, 0, 2f) == GelDot.AWAKE, "woken");
            dot.end(null);
            trail.rest(9f, 8f, 7f);
            check(trail.getX() == 9f && trail.getR() == 7f && trail.getTailR() == 0f, "at rest on another place");
            dot.gone(sound);

            float[] curve = GelDot.snapCurve(vals, 40, 1500f);
            check(curve.length == 80 && curve[5] > 0f && curve[45] > 0f, "a snap's curves");
        }
        // The liquid first: its dot ends with it.
        liquid.close();
        dot.begin(1);
        check(dot.next(false) == -1f, "closed");
        dot.close();
        System.out.println("dot: swipes, stirs its liquid, rests and closes");
    }

    static void frame(GelDot dot, GelTrail trail, GelSound sound, int item, long now, GelPhysics physics, float fingerX) {
        dot.begin(now);
        dot.row(60f, 0f);
        trail.step(item, now, physics, dot.items(), dot.rimLobes());
        trail.place(XS, YS, RS, 4, 1f, NONE, NONE, NONE);
        dot.show(trail, GelMenu.SQUIRCLE, fingerX, 150f, .5f, 3f, Float.isNaN(fingerX) ? 0 : 0xFF3080F0, 2f);
        dot.end(sound);
    }

    static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }
}
