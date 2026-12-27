package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

/**
 * The frame-time governor (engine/rust {@code governor}, engine/spec/governor): keeps the frame rate
 * up by lowering fidelity to what the device manages, liquid grid first, and raising it again when
 * there is room. Hand it every animated frame's work and the time since the frame before
 * ({@link #frame}); read the plan for the next frame with the getters, with no call. Main thread only.
 */
public final class GelGovernor implements AutoCloseable {
    private static final boolean FAST = Engine.fastCalls();
    private static final int BYTES = 64;

    /** Modes, as {@link GelFrame}'s quality modes: battery 30 fps, balanced 60 to the screen's, smooth 120, custom its cap. */
    public static final int BATTERY = 0, BALANCED = 1, SMOOTH = 2, CUSTOM = 3;
    /** What {@link #frame} did. */
    public static final int STAY = 0, DOWN = 1, UP = 2;

    private final ByteBuffer b;
    private final Handle handle;

    public GelGovernor() {
        Engine.require();
        b = ByteBuffer.allocateDirect(BYTES).order(ByteOrder.nativeOrder());
        long h = J.nNew();
        handle = new Handle(h, Restart.GOVERNOR, J::nFree);
        Cleanup.register(this, handle);
        if (!J.nBind(h, b)) throw new IllegalStateException("engine state buffer refused");
    }

    /** New settings: the quality mode and its frame cap, the screen's rate (Hz), and the fidelity it starts from. */
    public void set(int mode, int fpsCap, int screenHz, int cells, int liquidHz, int sparklePct, int rimLobes) {
        if (FAST) C.nSet(handle.now(), mode, fpsCap, screenHz, cells, liquidHz, sparklePct, rimLobes);
        else J.nSet(handle.now(), mode, fpsCap, screenHz, cells, liquidHz, sparklePct, rimLobes);
    }

    /** A frame ended: its work took {@code workMs}, {@code intervalMs} after the frame before. {@link #STAY}, {@link #DOWN} or {@link #UP}. */
    public int frame(float workMs, float intervalMs) {
        return FAST ? C.nFrame(handle.now(), workMs, intervalMs) : J.nFrame(handle.now(), workMs, intervalMs);
    }

    /** Fixed: stays at the settings as they are (bit-exact runs, the debug switch). */
    public void fixed(boolean fixed) { if (FAST) C.nFixed(handle.now(), fixed); else J.nFixed(handle.now(), fixed); }

    /** Whether it may make the liquid's cells bigger when even 24 frames a second can't be held (Performance › Bigger cells when slow, {@link GelChip#budget}'s ninth number). */
    public void mayBrake(boolean on) { if (FAST) C.nMayBrake(handle.now(), on); else J.nMayBrake(handle.now(), on); }

    public int fps() { return b.getInt(0); }
    public int liquidCells() { return b.getInt(4); }
    public int liquidHz() { return b.getInt(8); }
    public int rimLobes() { return b.getInt(12); }
    public float sparkles() { return b.getFloat(16); }
    public int rung() { return b.getInt(20); }
    public int rungs() { return b.getInt(24); }
    public int downs() { return b.getInt(28); }
    public int ups() { return b.getInt(32); }
    /** The fast and slow averages of the frames' work, ms. */
    public float fastMs() { return b.getFloat(36); }
    public float slowMs() { return b.getFloat(40); }
    /** The work a frame may take at this rung, ms. */
    public float budgetMs() { return b.getFloat(44); }
    /** The wait before a step up, ms. */
    public float holdMs() { return b.getFloat(48); }
    /** What the rung above is expected to cost against this one: 1, a frame's work doesn't grow with its rate. */
    public float ratioUp() { return b.getFloat(52); }
    public boolean isFixed() { return b.getInt(56) != 0; }

    /** The shortest time between frames, ms (0: every frame the screen draws). */
    public float framePeriodMs(int screenHz) { int f = fps(); return f >= screenHz ? 0f : 1000f / f; }

    @Override
    public void close() { handle.run(); }

    static final class C {
        private C() {}
        @CriticalNative static native void nSet(long h, int mode, int fpsCap, int screenHz, int cells, int liquidHz, int sparklePct, int rimLobes);
        @CriticalNative static native int nFrame(long h, float workMs, float intervalMs);
        @CriticalNative static native void nFixed(long h, boolean fixed);
        @CriticalNative static native void nMayBrake(long h, boolean on);
    }

    static final class J {
        private J() {}
        static native long nNew();
        static native void nFree(long h);
        @FastNative static native boolean nBind(long h, ByteBuffer io);
        static native void nSet(long h, int mode, int fpsCap, int screenHz, int cells, int liquidHz, int sparklePct, int rimLobes);
        static native int nFrame(long h, float workMs, float intervalMs);
        static native void nFixed(long h, boolean fixed);
        static native void nMayBrake(long h, boolean on);
    }
}
