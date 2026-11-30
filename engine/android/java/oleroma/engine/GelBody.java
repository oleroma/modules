package oleroma.engine;

import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;

/**
 * The goo dot's gel body (engine/rust {@code body::GelBody}, a port of swipely's {@code GooBody}),
 * with the same methods and values. Every call that changes it is one JNI call; what it shows is
 * read from a buffer the engine fills, with no JNI call per value. Not thread-safe: one thread, as
 * swipely's is. {@link #close()} frees it; so does the garbage collector if it is never closed.
 */
public final class GelBody implements AutoCloseable {
    public static final float STEP = 1f / 240f;
    public static final int MAX_STEPS = 12;
    public static final float REST = 0.004f;
    public static final float MAX_GAIN = 3f;
    public static final float MAX_SWING = 4f;
    public static final int RIM3 = 0;
    public static final int RIM4 = 2;
    public static final int BREATH = 4;
    public static final int RIMS = 5;
    public static final float BREATH_HZ = 1.5f;
    public static final float MAX_TENSION = 4000f;
    public static final float PUSH_TOP = 1f;
    public static final float MAX_PUSH = 60f;

    // The state the engine writes (engine/android/src/lib.rs, same order).
    private static final int SWING = 0, SWING_VEL = 1, FLAT = 2, FLAT_VEL = 3, RIM = 4, RIM_VEL = 9,
            AWAKE = 14, ENERGY = 15, LEVEL = 16, RIM_HZ = 17, HZ = 18, SETTLE_MS = 19, KICKS = 20,
            WAY = 21, GAIN = 22, SWING_QUAD = 23, FLAT_QUAD = 24, STATE = 25;

    private final FloatBuffer s;
    private final Handle handle;

    public GelBody() {
        Engine.require();
        ByteBuffer bytes = ByteBuffer.allocateDirect(STATE * 4).order(ByteOrder.nativeOrder());
        s = bytes.asFloatBuffer();
        long h = nNew();
        handle = new Handle(h);
        Cleanup.register(this, handle);
        if (!nBind(h, bytes)) throw new IllegalStateException("engine state buffer refused");
        // The engine keeps a pointer into bytes: s holds it alive as long as this object.
        keep = bytes;
    }

    @SuppressWarnings("unused")
    private final ByteBuffer keep;

    private long h() {
        return handle.h;
    }

    public void configure(float hz, float settleMs) { nConfigure(h(), hz, settleMs); }
    public void rimSprings(float tension, float modeDamp, float skin) { nRimSprings(h(), tension, modeDamp, skin); }
    public void rimSprings(float tension, float modeDamp) { rimSprings(tension, modeDamp, 0f); }
    public void reset() { nReset(h()); }
    public void advanceTo(long now) { nAdvanceTo(h(), now); }
    public void kick(float way, float gain, float carry, float top, int lobes, boolean breathes) {
        nKick(h(), way, gain, carry, top, lobes, breathes);
    }
    public void kick(float way, float gain) { kick(way, gain, 1f, MAX_SWING, 2, false); }
    /** {@code dv}: each rim shape's change of speed, then flat's ({@link #RIMS} + 1 values). */
    public void push(float[] dv) { nPush(h(), dv); }
    public void tug(float dv) { nTug(h(), dv); }

    public float getSwing() { return s.get(SWING); }
    public float getSwingVel() { return s.get(SWING_VEL); }
    public float getFlat() { return s.get(FLAT); }
    public float getFlatVel() { return s.get(FLAT_VEL); }
    /** Rim shape {@code k} (0 until {@link #RIMS}) as drawn now, swings, and its speed. */
    public float rim(int k) { return s.get(RIM + k); }
    public float rimVel(int k) { return s.get(RIM_VEL + k); }
    public boolean getAwake() { return s.get(AWAKE) != 0f; }
    public float getEnergy() { return s.get(ENERGY); }
    public float getLevel() { return s.get(LEVEL); }
    public float getRimHz() { return s.get(RIM_HZ); }
    public float getHz() { return s.get(HZ); }
    public float getSettleMs() { return s.get(SETTLE_MS); }
    public int getKicks() { return (int) s.get(KICKS); }
    public float getWay() { return s.get(WAY); }
    public float getGain() { return s.get(GAIN); }
    public float getSwingQuad() { return s.get(SWING_QUAD); }
    public float getFlatQuad() { return s.get(FLAT_QUAD); }

    /** The core's speed right after a kick (swipely's {@code GooBody.afterKick}). */
    public static float afterKick(float x, float v, float wd, float kick, float top) {
        Engine.require();
        return nAfterKick(x, v, wd, kick, top);
    }
    public static float limit(float x, float knee, float top) {
        Engine.require();
        return nLimit(x, knee, top);
    }

    @Override
    public void close() { handle.run(); }

    /** Frees the native body once, whether by close() or by the cleaner. */
    private static final class Handle implements Runnable {
        volatile long h;
        Handle(long h) { this.h = h; }
        @Override
        public synchronized void run() {
            long x = h;
            h = 0;
            if (x != 0) nFree(x);
        }
    }

    private static native long nNew();
    private static native void nFree(long h);
    private static native boolean nBind(long h, ByteBuffer state);
    private static native void nConfigure(long h, float hz, float settleMs);
    private static native void nRimSprings(long h, float tension, float modeDamp, float skin);
    private static native void nKick(long h, float way, float gain, float carry, float top, int lobes, boolean breathes);
    private static native void nPush(long h, float[] dv);
    private static native void nTug(long h, float dv);
    private static native void nReset(long h);
    private static native void nAdvanceTo(long h, long now);
    private static native float nAfterKick(float x, float v, float wd, float kick, float top);
    private static native float nLimit(float x, float knee, float top);
}
