package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;

/**
 * The goo dot whole: its liquid on a thread of its own, the finger that throws it, how its liquid and
 * its body push each other, its sound, the performance level's frame rate, and when it rests. The app
 * says where its items are ({@link GelTrail}) and draws it ({@link GelMenu#dot}). Each frame, on one
 * thread (the app's main thread):
 *
 * <pre>
 * dot.begin(now);
 * dot.row(dx, dy);                                     // one item's step along the row
 * boolean moving = trail.step(item, now, physics, dot.items(), dot.rimLobes());
 * trail.place(xs, ys, rs, n, scale, NaN, NaN, NaN);
 * dot.show(trail, type, fingerX, fingerY, share, limit, ink, density);
 * menu.begin(); ... menu.dot(type, trail, fingerX, fingerY, share, limit); ... menu.show();
 * dot.end(sound);
 * float wait = dot.next(moving);                       // ms to the next frame; -1: none until something happens
 * </pre>
 *
 * <p>The settings go to {@link #values}, which hands them to the liquid too.
 */
public final class GelDot implements AutoCloseable {
    /** What {@link #state} gives: its liquid moves, only drifts (the idle rate does), or nothing moves and it isn't stepped. */
    public static final int AWAKE = 2, IDLE = 1, ASLEEP = 0;
    /** The system's power mode, for {@link #power}. */
    public static final int BATTERY = 0, NORMAL = 1, PERFORMANCE = 2;

    // The shared buffer's slots (engine/android/src/dot.rs).
    private static final int STATE = 0, LIVE = 1, ENERGY = 2, FLOW = 3, SLIP = 5, SPIN = 7, RING = 8, ITEMS = 9, FINGER = 10,
        DOWN = 12, FPS = 13, LIQUID_HZ = 14, CELLS = 15, SPARKLES = 16, RIM_LOBES = 17, IDLE_FPS = 18, RUNG = 19, WORK_MS = 20,
        STEPS = 21, SIZE = 22;

    private static final boolean FAST = Engine.fastCalls();

    private final FloatBuffer s;
    private final Handle handle;
    @SuppressWarnings("unused")
    private final ByteBuffer keep;
    private final GelFluid liquid;
    private long frameMs;
    private long frameId;

    /** The dot {@code liquid} is in: one dot a liquid, which steps it from now on. */
    public GelDot(GelFluid liquid) {
        Engine.require();
        if (liquid.ridden()) throw new IllegalStateException("another dot steps this liquid");
        this.liquid = liquid;
        ByteBuffer bytes = ByteBuffer.allocateDirect(SIZE * 4).order(ByteOrder.nativeOrder());
        s = bytes.asFloatBuffer();
        keep = bytes;
        long h = J.nNew(liquid.handle());
        if (h == 0) throw new IllegalStateException("no thread for the goo's liquid");
        handle = new Handle(h, Restart.DOT, J::nFree);
        // Its thread ends before the liquid goes, whichever is closed first.
        liquid.ride(handle);
        Cleanup.register(this, handle);
        if (!J.nBind(h, bytes)) throw new IllegalStateException("engine state buffer refused");
    }

    private long h() {
        // (The liquid follows an engine started afresh here: nothing else calls it each frame.)
        liquid.handle();
        return handle.now();
    }

    /** The app's settings ({@link GelChip#settings}' values in order), the dot's and its liquid's; false: not those. */
    public boolean values(float[] vals) { return J.nValues(h(), liquid.handle(), vals); }

    /** The system's power mode ({@link #BATTERY}...) and the screen's rate ({@link Device} reads both): with the settings they pick the performance level. */
    public void power(int mode, int screenHz) {
        if (FAST) C.nPower(h(), mode, screenHz); else J.nPower(h(), mode, screenHz);
    }

    /**
     * Every frame, as the one after it starts, before its {@link #begin}: the app's thread worked
     * {@code workMs} on it, and this one came {@code intervalMs} after it. All are in the {@link #record};
     * by those that {@link #next} asked for at the full rate, the engine lowers the frame rate when the
     * device can't keep up.
     */
    public void work(float workMs, float intervalMs) {
        if (FAST) C.nWork(h(), workMs, intervalMs); else J.nWork(h(), workMs, intervalMs);
    }

    /** The finger is at ({@code x}, {@code y}) at {@code t}, ms (the touch event's own time). */
    public void finger(long t, float x, float y) {
        if (FAST) C.nFinger(h(), t, x, y); else J.nFinger(h(), t, x, y);
    }

    /** The finger lifted, or a new one is about to touch. */
    public void lift() {
        if (FAST) C.nLift(h()); else J.nLift(h());
    }

    /** A new frame at {@code now}, ms on the touch events' clock. */
    public void begin(long now) {
        frameMs = now;
        frameId++;
        J.nBegin(h(), now);
    }

    /** One item's step along the row the dot snaps along, px, for {@link #items}. */
    public void row(float dx, float dy) {
        if (FAST) C.nRow(h(), dx, dy); else J.nRow(h(), dx, dy);
    }

    /**
     * The dot where {@code trail} has it, shaped {@code type} ({@link GelMenu}'s), the finger pulling
     * at it as {@link GelMenu#dot} draws it. {@code pour}: the ink of the item it is on (ARGB; 0:
     * the liquid's own pours back); {@code density}: px a dp. Its liquid pushes the trail's body back
     * as the settings say. One a frame holds the liquid: the first. Gives {@link #state}. A new
     * swipe's first frame waits for its liquid, a moment.
     */
    public int show(GelTrail trail, int type, float pullX, float pullY, float share, float limit, int pour, float density) {
        return J.nShow(h(), trail.h(), type, pullX, pullY, share, limit, pour, density);
    }

    /** The frame is drawn: {@code sound} (null: none) plays what the dot and its liquid did, and lets go by itself where the settings have no sound. */
    public void end(GelSound sound) { J.nEnd(h(), sound == null ? 0 : sound.handle()); }

    /** The menu is gone: its sounds let go, and the next frame is a new swipe's. */
    public void gone(GelSound sound) { J.nGone(h(), sound == null ? 0 : sound.handle()); }

    /**
     * How long after this frame the next one is due, ms: 0 as soon as the screen takes it, -1 none
     * until something happens. {@code moving}: something else on the screen moves by itself.
     */
    public float next(boolean moving) {
        return FAST ? C.nNext(h(), moving) : J.nNext(h(), moving);
    }

    /** {@link #AWAKE}, {@link #IDLE} or {@link #ASLEEP}, as of the last {@link #show}. */
    public int state() { return (int) s.get(STATE); }
    /** Whether its liquid stepped lately; else what it does is 0. */
    public boolean live() { return s.get(LIVE) != 0f; }
    /** How stirred its surface is, 0 to 1, how it flows and slips along the dot's wall (surface sizes a second) and turns (radians a second). */
    public float energy() { return s.get(ENERGY); }
    public float flowX() { return s.get(FLOW); }
    public float flowY() { return s.get(FLOW + 1); }
    public float slipX() { return s.get(SLIP); }
    public float slipY() { return s.get(SLIP + 1); }
    public float spin() { return s.get(SPIN); }
    /** How hard its body rings from its snaps. */
    public float ring() { return s.get(RING); }
    /** How fast the finger goes along the row, items a second (NaN unknown), and over the screen, px a second. */
    public float items() { return s.get(ITEMS); }
    public float fingerVx() { return s.get(FINGER); }
    public float fingerVy() { return s.get(FINGER + 1); }
    public boolean fingerDown() { return s.get(DOWN) != 0f; }
    /** The frame this is: its time, ms, and its number. */
    public long frameMs() { return frameMs; }
    public long frameId() { return frameId; }

    /** What the performance level spends now: frames and liquid steps a second (120: every frame), cells across the liquid, its share of sparkles, the rim's most lobes, the idle rate. */
    public int fps() { return (int) s.get(FPS); }
    public int liquidHz() { return (int) s.get(LIQUID_HZ); }
    public int cells() { return (int) s.get(CELLS); }
    public float sparkles() { return s.get(SPARKLES); }
    public int rimLobes() { return (int) s.get(RIM_LOBES); }
    public int idleFps() { return (int) s.get(IDLE_FPS); }
    /** How many steps down from the level's best the engine is now. */
    public int rung() { return (int) s.get(RUNG); }
    /** The liquid's work for the last frame that stepped it, ms, and the steps it ever took. */
    public float liquidMs() { return s.get(WORK_MS); }
    public int steps() { return (int) s.get(STEPS); }

    /**
     * The frames' record, always on: the latest swipe (to {@link #gone}) that lasted 2 seconds or more, its
     * rests counted in, its last 6 seconds, as CSV for the app to write to a file. Null when there is nothing new: ask after
     * {@link #gone} and now and then while the menu is open.
     */
    public String record() { return J.nRecord(h()); }

    /** For a debug line: the system's power mode, the frame rate and step down the engine chose, its liquid's cells, the work against its budget, ms. */
    public String governorLine() { return J.nReadout(h(), 0); }
    /** The same: frames and liquid steps a second, a step's time, made anew twice a second. Empty before the first. */
    public String frameLine() { return J.nReadout(h(), 1); }
    /** The same: how long until this run is kept in the {@link #record}. */
    public String recordLine() { return J.nReadout(h(), 2); }
    /** The {@link #record} in a few lines: each column's middle and its worst. */
    public String recordSummary() { return J.nReadout(h(), 3); }

    /** The sound's signals ({@link GelFeedback}'s order) as of the last {@link #end}, for a readout. */
    public void signals(float[] to) { J.nSignals(h(), to); }

    /**
     * One snap, as the settings {@code vals} ({@link GelChip#settings}' values) make its liquid answer,
     * {@code n} times over {@code ms}: first how fast it flows, then how stirred it is, 0 to 1 each.
     * Null: not those settings.
     */
    public static float[] snapCurve(float[] vals, int n, float ms) { return J.nSnapCurve(vals, n, ms); }

    @Override
    public void close() { handle.run(); }

    static final class C {
        private C() {}
        @CriticalNative static native void nPower(long h, int mode, int screenHz);
        @CriticalNative static native void nWork(long h, float workMs, float intervalMs);
        @CriticalNative static native void nFinger(long h, long t, float x, float y);
        @CriticalNative static native void nLift(long h);
        @CriticalNative static native void nRow(long h, float dx, float dy);
        @CriticalNative static native float nNext(long h, boolean moving);
    }

    static final class J {
        private J() {}
        static native long nNew(long liquid);
        static native void nFree(long h);
        @FastNative static native boolean nBind(long h, ByteBuffer io);
        static native boolean nValues(long h, long liquid, float[] vals);
        static native void nBegin(long h, long now);
        static native int nShow(long h, long trail, int type, float pullX, float pullY, float share, float limit, int pour, float density);
        static native void nEnd(long h, long sound);
        static native void nGone(long h, long sound);
        static native void nSignals(long h, float[] to);
        static native String nRecord(long h);
        static native String nReadout(long h, int which);
        static native float[] nSnapCurve(float[] vals, int n, float ms);
        static native void nPower(long h, int mode, int screenHz);
        static native void nWork(long h, float workMs, float intervalMs);
        static native void nFinger(long h, long t, float x, float y);
        static native void nLift(long h);
        static native void nRow(long h, float dx, float dy);
        static native float nNext(long h, boolean moving);
    }
}
