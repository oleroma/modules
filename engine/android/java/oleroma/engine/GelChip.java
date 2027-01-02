package oleroma.engine;

import android.view.Surface;
import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;

/**
 * The goo dot drawn by the engine on the graphics chip (engine/android {@code chip.rs}): the
 * engine's liquid (Goo lab's and Oryx's, on the graphics chip) in the dot, drawn with the shared
 * look straight onto a see-through {@link Surface} the app gives it (a {@code SurfaceView} in its
 * overlay, under its icons). The app calls {@link #frame} once a frame with where the dot is and
 * what presses it; the frame's times are read back by the getters. Main thread only.
 */
public final class GelChip implements AutoCloseable {
    private static final boolean FAST = Engine.fastCalls();
    private static final int OUT = 10;

    private final FloatBuffer s;
    private final Handle handle;
    @SuppressWarnings("unused")
    private final ByteBuffer keep;

    /** A dot with {@code app}'s goo profile ("swipely"). */
    public GelChip(String app) {
        Engine.require();
        ByteBuffer bytes = ByteBuffer.allocateDirect(OUT * 4).order(ByteOrder.nativeOrder());
        s = bytes.asFloatBuffer();
        keep = bytes;
        long h = J.nNew(app);
        handle = new Handle(h, Restart.CHIP, J::nFree);
        Cleanup.register(this, handle);
        if (!J.nBind(h, bytes)) throw new IllegalStateException("engine state buffer refused");
    }

    /** Draws onto {@code surface}, {@code w} by {@code h} px, from now on; null when it can, else why not. */
    public String attach(Surface surface, int w, int h) {
        String e = J.nAttach(handle.now(), surface, w, h);
        return e == null || e.isEmpty() ? null : e;
    }

    /** The surface is going away: stop drawing on it (the liquid stays). */
    public void detach() { J.nDetach(handle.now()); }

    /** Sets a setting by its engine name (Goo lab's); false when there's none. */
    public boolean set(String name, float value) { return J.nSet(handle.now(), name, value); }

    /** The graphics chip, the surface, the grid and what went wrong last, for a status line. */
    public String status() { return J.nStatus(handle.now()); }

    /** Makes the graphics chip ready (device, look, the liquid's compiled passes) on a thread of its own: call it as the app starts, so no swipe waits for it. */
    public void prepare() { J.nPrepare(handle.now()); }

    /** Every setting at once, one number a setting in {@link #settings}' order, as the app's page saved them; false if the count is wrong. */
    public boolean values(float[] vals) { return J.nValues(handle.now(), vals); }

    /**
     * Every setting as Goo lab lists them, JSON: a list of {group, name, label, default (app
     * {@code app}'s own), min, max, step, about, log (its slider runs over its logarithm), lab
     * (Goo lab's own control, or one that does nothing in {@code app}: its page leaves it out)}, and where
     * it has one, last (what its last stop is called) and colour (it is part of a {@link GelColour}:
     * show those settings as one row). {@link GelSlider} says how its slider steps and its number reads.
     */
    public static String settings(String app) { return J.nSettings(app); }

    /**
     * The settings {@code app} saved, {@code vals} by their {@code names}, brought up to this engine
     * from any older one's, as JSON: {"vals": every setting's value in {@link #settings}' order,
     * "became": {name: value} for the app to save, "gone": the old names to forget once it did}. A
     * name this engine doesn't know isn't among those. Null if the counts differ.
     */
    public static String restore(String app, String[] names, float[] vals) { return J.nRestore(app, names, vals); }

    /** Whether each setting does anything with the settings {@code vals} (the page hides the rest); null if the count is wrong. */
    public static boolean[] shown(float[] vals) { return J.nShown(vals); }


    /**
     * Every setting, one number a setting in {@link #settings}' order, as app {@code app}'s own
     * settings make them: its profile, each of {@code keys} (the app's own setting names) read
     * from the app's value in {@code vals}. Null if the counts differ.
     */
    public static float[] appValues(String app, String[] keys, float[] vals) { return J.nAppValues(app, keys, vals); }

    /**
     * One frame at {@code nowNs}: the dot at ({@code x}, {@code y}) on the surface, {@code r} round,
     * in dp; pressed at ({@code fx}, {@code fy}) when {@code pressed}; {@code density} px a dp.
     * {@code r} 0: no dot (the surface is cleared once). True while a dot is drawn.
     */
    public boolean frame(long nowNs, float x, float y, float r, float fx, float fy, boolean pressed, float density) {
        int k = FAST ? C.nFrame(handle.now(), nowNs, x, y, r, fx, fy, pressed, density)
                     : J.nFrame(handle.now(), nowNs, x, y, r, fx, fy, pressed, density);
        return k != 0;
    }

    /** Ink of {@code argb} poured in at ({@code x}, {@code y}) dp from the dot's middle, its radius {@code r}. */
    public void pour(float x, float y, float r, int argb) {
        if (FAST) C.nPour(handle.now(), x, y, r, argb); else J.nPour(handle.now(), x, y, r, argb);
    }

    /**
     * What the performance level spends, from the settings {@code vals} alone: the level Power
     * picks, or with Follow system the one the system's power {@code mode} ({@link #BATTERY}..)
     * means. {@code out}, 8 numbers or 9: the level as AnimQuality numbers it, frame cap, liquid steps
     * a second, sparkles share, the liquid's cells across a dot, rim lobes, liquid rim (1 or 0),
     * idle frame rate, whether the governor may brake (1 or 0, {@link GelGovernor#mayBrake}). False if the count is wrong.
     */
    public static boolean budget(float[] vals, int mode, float[] out) { return J.nBudget(vals, mode, out); }

    /**
     * What the settings {@code vals} come to in a dot {@code r} dp round, where that isn't the
     * number set, to show beside each: JSON, a setting's name and its note, such as
     * {"finger_width": "14.0 px"}. {@code mode} as {@link #budget}'s.
     */
    public static String notes(float[] vals, int mode, float r) { return J.nNotes(vals, mode, r); }

    /** Battery saver, as the system's power mode says ({@link #power}). */
    public static final int BATTERY = 0;
    public static final int NORMAL = 1;
    public static final int PERFORMANCE = 2;
    /** The app's own frame cap. */
    public static final int CUSTOM = 3;

    /**
     * The system's power mode ({@link #BATTERY}, {@link #NORMAL}, {@link #PERFORMANCE}, or
     * {@link #CUSTOM} with frame cap {@code cap}) and the screen's refresh rate, Hz: what the
     * engine's frame rate aims at (30, 60 up to the screen's, 120; never below 24).
     */
    public void power(int mode, int cap, int screenHz) {
        if (FAST) C.nPower(handle.now(), mode, cap, screenHz); else J.nPower(handle.now(), mode, cap, screenHz);
    }

    /**
     * A frame ended: the app's work took {@code workMs} and it came {@code intervalMs} after the
     * last one. The frame rate to draw at now (the engine drops it when frames run late, and only
     * at 24 makes the liquid's grid coarser, see {@link #isBraked}).
     */
    public int pace(float workMs, float intervalMs) {
        return FAST ? C.nPace(handle.now(), workMs, intervalMs) : J.nPace(handle.now(), workMs, intervalMs);
    }

    /** The last frame's steps of the liquid. */
    public int getSteps() { return (int) s.get(0); }
    /** The liquid's grid: cells across and down. */
    public int getCellsX() { return (int) s.get(1); }
    public int getCellsY() { return (int) s.get(2); }
    /** The last frame's times, ms: the liquid's input worked out, its steps handed to the graphics chip, the wait for the surface, the dot drawn and handed over. */
    public float getInputMs() { return s.get(3); }
    public float getLiquidMs() { return s.get(4); }
    public float getWaitMs() { return s.get(5); }
    public float getDrawMs() { return s.get(6); }
    /** Frames drawn so far. */
    public int getFrames() { return (int) s.get(7); }
    /** The frame rate the engine aims at now. */
    public int getFps() { return (int) s.get(8); }
    /** Whether the engine's brake is on: the liquid's grid one level coarser, for the session. */
    public boolean isBraked() { return s.get(9) != 0f; }

    @Override
    public void close() { handle.run(); }

    static final class C {
        private C() {}
        @CriticalNative static native int nFrame(long h, long now, float x, float y, float r, float fx, float fy, boolean pressed, float density);
        @CriticalNative static native void nPour(long h, float x, float y, float r, int argb);
        @CriticalNative static native void nPower(long h, int mode, int cap, int hz);
        @CriticalNative static native int nPace(long h, float work, float interval);
    }

    static final class J {
        private J() {}
        static native long nNew(String app);
        static native void nFree(long h);
        @FastNative static native boolean nBind(long h, ByteBuffer io);
        static native String nAttach(long h, Surface surface, int w, int h2);
        static native void nDetach(long h);
        static native boolean nSet(long h, String name, float value);
        static native String nStatus(long h);
        static native String nSettings(String app);
        static native String nRestore(String app, String[] names, float[] vals);
        static native boolean[] nShown(float[] vals);
        static native boolean nValues(long h, float[] vals);
        static native void nPrepare(long h);
        static native float[] nAppValues(String app, String[] keys, float[] vals);
        static native String nNotes(float[] vals, int mode, float r);
        static native boolean nBudget(float[] vals, int mode, float[] out);
        static native int nFrame(long h, long now, float x, float y, float r, float fx, float fy, boolean pressed, float density);
        static native void nPour(long h, float x, float y, float r, int argb);
        static native void nPower(long h, int mode, int cap, int hz);
        static native int nPace(long h, float work, float interval);
    }
}
