package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;

/**
 * The goo dot's gel body (engine/rust {@code body::GelBody}, a port of swipely's {@code GooBody}),
 * with the same methods and values. Every call that changes it is one native call (a plain C call on ART, see {@link Calls}); what it shows is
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

    // The shared buffer (engine/android/src/lib.rs, same order): IN floats Java writes before a
    // call (push's speeds), then the state the engine writes after every call that changes it.
    private static final int IN = RIMS + 1;
    private static final int SWING = IN, SWING_VEL = IN + 1, FLAT = IN + 2, FLAT_VEL = IN + 3,
            RIM = IN + 4, RIM_VEL = IN + 9, AWAKE = IN + 14, ENERGY = IN + 15, LEVEL = IN + 16,
            RIM_HZ = IN + 17, HZ = IN + 18, SETTLE_MS = IN + 19, KICKS = IN + 20, WAY = IN + 21,
            GAIN = IN + 22, SWING_QUAD = IN + 23, FLAT_QUAD = IN + 24, SIZE = IN + 25;

    /** Whether calls go through the critical natives (see {@link Calls}); fixed once loaded. */
    private static final boolean FAST;
    static {
        FAST = Engine.fastCalls();
    }

    private final FloatBuffer s;
    final Handle handle;
    // The engine keeps a pointer into this buffer: holding it here keeps it alive as long as this object.
    @SuppressWarnings("unused")
    private final ByteBuffer keep;
    /** The trail whose body this is a view of (null: its own body). */
    @SuppressWarnings("unused")
    private final Object owner;

    public GelBody() {
        Engine.require();
        ByteBuffer bytes = ByteBuffer.allocateDirect(SIZE * 4).order(ByteOrder.nativeOrder());
        s = bytes.asFloatBuffer();
        keep = bytes;
        owner = null;
        long h = J.nNew();
        handle = new Handle(h, Restart.BODY, J::nFree);
        Cleanup.register(this, handle);
        if (!J.nBind(h, bytes)) throw new IllegalStateException("engine state buffer refused");
    }

    /**
     * A view onto a body {@code owner} holds (a {@link GelTrail}'s), through handle {@code h}: it reads
     * and drives that body. The owner frees it, with itself; {@link #close()} on a view does nothing.
     */
    GelBody(long h, Object owner) {
        ByteBuffer bytes = ByteBuffer.allocateDirect(SIZE * 4).order(ByteOrder.nativeOrder());
        s = bytes.asFloatBuffer();
        keep = bytes;
        this.owner = owner;
        // The engine frees the view with its trail; this handle is only zeroed then.
        handle = new Handle(h, Restart.NOTHING, x -> {});
        if (!J.nBind(h, bytes)) throw new IllegalStateException("engine state buffer refused");
    }

    long h() {
        return handle.now();
    }

    public void configure(float hz, float settleMs) {
        if (FAST) C.nConfigure(h(), hz, settleMs); else J.nConfigure(h(), hz, settleMs);
    }
    public void rimSprings(float tension, float modeDamp, float skin) {
        if (FAST) C.nRimSprings(h(), tension, modeDamp, skin); else J.nRimSprings(h(), tension, modeDamp, skin);
    }
    public void rimSprings(float tension, float modeDamp) { rimSprings(tension, modeDamp, 0f); }
    public void reset() {
        if (FAST) C.nReset(h()); else J.nReset(h());
    }
    public void advanceTo(long now) {
        if (FAST) C.nAdvanceTo(h(), now); else J.nAdvanceTo(h(), now);
    }
    /**
     * A frame's calls in one: {@link #configure}, {@link #rimSprings} and {@link #advanceTo}, in that
     * order, with the same result as the three, for one native call.
     */
    public void step(long now, float hz, float settleMs, float tension, float modeDamp, float skin) {
        if (FAST) C.nStep(h(), now, hz, settleMs, tension, modeDamp, skin);
        else J.nStep(h(), now, hz, settleMs, tension, modeDamp, skin);
    }
    public void kick(float way, float gain, float carry, float top, int lobes, boolean breathes) {
        if (FAST) C.nKick(h(), way, gain, carry, top, lobes, breathes);
        else J.nKick(h(), way, gain, carry, top, lobes, breathes);
    }
    public void kick(float way, float gain) { kick(way, gain, 1f, MAX_SWING, 2, false); }
    /** {@code dv}: each rim shape's change of speed, then flat's ({@link #RIMS} + 1 values). */
    public void push(float[] dv) {
        for (int i = 0; i < IN; i++) s.put(i, dv[i]);
        if (FAST) C.nPush(h()); else J.nPush(h());
    }
    public void tug(float dv) {
        if (FAST) C.nTug(h(), dv); else J.nTug(h(), dv);
    }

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
        return FAST ? C.nAfterKick(x, v, wd, kick, top) : J.nAfterKick(x, v, wd, kick, top);
    }
    public static float limit(float x, float knee, float top) {
        return FAST ? C.nLimit(x, knee, top) : J.nLimit(x, knee, top);
    }

    @Override
    public void close() {
        if (owner == null) handle.run();
    }

    /** The natives as {@code @CriticalNative}: what ART calls (see {@link Calls}). */
    static final class C {
        private C() {}
        @CriticalNative static native void nConfigure(long h, float hz, float settleMs);
        @CriticalNative static native void nRimSprings(long h, float tension, float modeDamp, float skin);
        @CriticalNative static native void nKick(long h, float way, float gain, float carry, float top, int lobes, boolean breathes);
        @CriticalNative static native void nPush(long h);
        @CriticalNative static native void nTug(long h, float dv);
        @CriticalNative static native void nReset(long h);
        @CriticalNative static native void nAdvanceTo(long h, long now);
        @CriticalNative static native void nStep(long h, long now, float hz, float settleMs, float tension, float modeDamp, float skin);
        @CriticalNative static native float nAfterKick(float x, float v, float wd, float kick, float top);
        @CriticalNative static native float nLimit(float x, float knee, float top);
    }

    /** The same natives through ordinary JNI, and the ones that need it (made, bound and freed once). */
    static final class J {
        private J() {}
        static native long nNew();
        static native void nFree(long h);
        @FastNative static native boolean nBind(long h, ByteBuffer io);
        static native void nConfigure(long h, float hz, float settleMs);
        static native void nRimSprings(long h, float tension, float modeDamp, float skin);
        static native void nKick(long h, float way, float gain, float carry, float top, int lobes, boolean breathes);
        static native void nPush(long h);
        static native void nTug(long h, float dv);
        static native void nReset(long h);
        static native void nAdvanceTo(long h, long now);
        static native void nStep(long h, long now, float hz, float settleMs, float tension, float modeDamp, float skin);
        static native float nAfterKick(float x, float v, float wd, float kick, float top);
        static native float nLimit(float x, float knee, float top);
    }
}
