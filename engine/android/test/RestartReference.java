import oleroma.engine.Engine;
import oleroma.engine.GelBody;
import oleroma.engine.GelGovernor;
import oleroma.engine.GelTrail;

/**
 * Engine.restart through the Java bridge: every object the app holds stays the one it is, keeps its
 * settings and starts afresh on its next call, once.
 *   java -Djava.library.path=<dir of libengine_jni> -cp <classes> RestartReference
 */
public final class RestartReference {
    public static void main(String[] args) {
        if (!Engine.available()) throw new IllegalStateException("library didn't load", Engine.failure());
        try (GelBody body = new GelBody(); GelTrail trail = new GelTrail(); GelGovernor governor = new GelGovernor()) {
            governor.set(GelGovernor.SMOOTH, 0, 120, 60, 120, 100, 4);
            int fps = governor.fps(), first = governor.rung();
            long now = 1000;
            for (int round = 0; round < 2; round++) {
                body.configure(3f, 400f);
                body.kick(1f, 1f);
                trail.getBody().configure(3f, 400f);
                trail.getBody().kick(1f, 1f);
                for (int k = 0; k < 400 && governor.rung() == first; k++) governor.frame(30f, 33f);
                check(governor.rung() > first, "late frames step it down");
                body.advanceTo(now += 16);
                body.advanceTo(now += 16);
                check(body.getAwake() && trail.getBody().getAwake(), "both move");

                check(Engine.restart(), "restarted");
                body.advanceTo(now += 16);
                check(!body.getAwake() && body.getSwing() == 0f, "at rest");
                check(body.getHz() == 3f, "with its settings");
                trail.tailR(1f);
                check(!trail.getBody().getAwake(), "the trail's body too");
                governor.frame(1f, 8f);
                check(governor.rung() == first && governor.fps() == fps, "nothing learnt");
                // Once: what moves from now on goes on moving.
                body.kick(1f, 1f);
                body.advanceTo(now += 16);
                body.advanceTo(now += 16);
                check(body.getAwake() && body.getSwing() != 0f, "it moves again");
            }
        }
        GelBody closed = new GelBody();
        closed.close();
        check(Engine.restart(), "restarted");
        closed.kick(1f, 1f);
        System.out.println("restart: every object starts afresh, once, with its settings");
    }

    static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }
}
