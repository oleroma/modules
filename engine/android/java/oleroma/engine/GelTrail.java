package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;

/**
 * The goo accent's motion along a row of items (engine/rust {@code trail::GooTrail}, a port of
 * swipely's {@code GooTrail}), with the same methods and values: where it is drawn, as a fractional
 * item index; its head, tail and size; its overshoot, squash and rim lobes from its gel body
 * ({@link #getBody()}), which each snap kicks.
 *
 * <p>Differences from swipely's class: the animation quality's most rim lobes is passed to
 * {@link #step} (swipely reads {@code AnimQuality.rimLobes} inside); {@link #cue} plans the taps in a
 * {@link GelTaps} the app holds (swipely's {@code BounceTaps} is one object); the {@code BodyDrive}
 * swipely's trail holds stays the app's. Each call is one native call (a plain C call on ART); what
 * it shows is read from a buffer the engine fills. One thread, as swipely's. {@link #close()} frees
 * it and its body; so does the garbage collector.
 */
public final class GelTrail implements AutoCloseable {
    public static final float HEAD_MS = 16f;
    public static final float TAIL_MS = 42f;
    public static final float SIZE_MS = 22f;
    public static final long CUE_FRAME_MS = 100L;
    public static final float MAX_STEP_MS = 50f;
    public static final float OVERSHOOT = 0.35f;
    public static final float FLATTEN = 0.35f;
    public static final float OFFSET_KNEE = 0.4f;
    public static final float OFFSET_TOP = 0.6f;
    public static final float FLAT_KNEE = 1f;
    public static final float FLAT_TOP = 1.5f;
    public static final float RIM_KNEE = 0.7f;
    public static final float RIM_TOP = 1f;
    public static final float RIM_MOST = 0.37f;
    public static final float TUG_RATE = 6f;
    public static final float RIM_RATE = 10f;

    // The shared buffer (engine/android/src/trail.rs): the physics (13) and a liquid push (6) Java
    // writes, then the state the engine writes.
    private static final int PUSH = 13, IN = 19;
    private static final int HEAD = IN, TAIL = IN + 1, SIZE_ = IN + 2, BOUNCE = IN + 3, SQUASH = IN + 4,
            RIM3X = IN + 5, RIM3Y = IN + 6, RIM4X = IN + 7, RIM4Y = IN + 8, RIMMED = IN + 9, RIM_SIZE = IN + 10,
            DIRECTION = IN + 11, HEAD_BEFORE = IN + 12, STEP_MS = IN + 13, FINGER_SPEED = IN + 14, SIZE = IN + 15;

    private static final boolean FAST = Engine.fastCalls();

    private final FloatBuffer s;
    private final Handle handle;
    @SuppressWarnings("unused")
    private final ByteBuffer keep;
    private final GelBody body;

    /** The physics the engine has now (see {@link #use}). */
    private GelPhysics physics;
    private boolean physicsSent;

    public GelTrail() {
        Engine.require();
        ByteBuffer bytes = ByteBuffer.allocateDirect(SIZE * 4).order(ByteOrder.nativeOrder());
        s = bytes.asFloatBuffer();
        keep = bytes;
        long h = J.nNew();
        handle = new Handle(h, Restart.TRAIL, J::nFree);
        Cleanup.register(this, handle);
        if (!J.nBind(h, bytes)) throw new IllegalStateException("engine state buffer refused");
        body = new GelBody(J.nBody(h), this);
        handle.freeWith(body.handle);
    }

    private long h() {
        return handle.now();
    }

    /** Hands the engine {@code p} if it isn't what it has. */
    private void use(GelPhysics p) {
        if (physicsSent && (p == physics || (p != null && p.equals(physics)))) return;
        if (p != null) p.writeTo(s, 0);
        if (FAST) C.nPhysics(h(), p != null); else J.nPhysics(h(), p != null);
        physics = p;
        physicsSent = true;
    }

    /**
     * Moves toward item {@code to} (-1: none) for the frame at {@code now}, ms, its body ringing with
     * {@code physics} (null: none), kicked harder the faster the finger moves along the row
     * ({@code fingerItems}, items a second; NaN unknown), its rim in up to {@code rimLobes} lobes (the
     * animation quality's). True while it still moves.
     */
    public boolean step(int to, long now, GelPhysics physics, float fingerItems, int rimLobes) {
        use(physics);
        return FAST ? C.nStep(h(), to, now, fingerItems, rimLobes) : J.nStep(h(), to, now, fingerItems, rimLobes);
    }

    /**
     * The liquid inside pushes the body back, over {@code dtS} seconds (swipely's {@code liquidPush}):
     * {@code push} is six values or null (not known).
     */
    public void liquidPush(GelPhysics physics, float flowAlong, float perItem, float[] push, float angle, float dtS, int lobes) {
        use(physics);
        if (push != null) for (int i = 0; i < 6; i++) s.put(PUSH + i, push[i]);
        if (FAST) C.nLiquidPush(h(), flowAlong, perItem, push != null, angle, dtS, lobes);
        else J.nLiquidPush(h(), flowAlong, perItem, push != null, angle, dtS, lobes);
    }

    /**
     * A tick is about to play for item {@code to} (-1: none), at {@code now}, ms: tells {@code taps}
     * what the next {@link #step} does to the body. Without {@code physics}, no taps.
     */
    public void cue(int to, GelPhysics physics, long now, GelTaps taps) {
        use(physics);
        if (FAST) C.nCue(h(), to, now, taps.h()); else J.nCue(h(), to, now, taps.h());
    }

    /** Forgets the motion: the next step puts the accent straight where it belongs. */
    public void reset() {
        if (FAST) C.nReset(h()); else J.nReset(h());
    }

    /** Radius of the tail's blob for a head of radius {@code r}. */
    public float tailR(float r) {
        return FAST ? C.nTailR(h(), r) : J.nTailR(h(), r);
    }

    public float getHead() { return s.get(HEAD); }
    public float getTail() { return s.get(TAIL); }
    public float getSize() { return s.get(SIZE_); }
    public float getBounce() { return s.get(BOUNCE); }
    public float getSquash() { return s.get(SQUASH); }
    public float getRim3x() { return s.get(RIM3X); }
    public float getRim3y() { return s.get(RIM3Y); }
    public float getRim4x() { return s.get(RIM4X); }
    public float getRim4y() { return s.get(RIM4Y); }
    public boolean getRimmed() { return s.get(RIMMED) != 0f; }
    public float getRimSize() { return s.get(RIM_SIZE); }
    public float getDirection() { return s.get(DIRECTION); }
    public float getHeadBefore() { return s.get(HEAD_BEFORE); }
    public float getStepMs() { return s.get(STEP_MS); }
    /** How fast the finger moved along the row at the last step, items a second (NaN unknown). */
    public float getFingerSpeed() { return s.get(FINGER_SPEED); }

    /** Its gel body: read it, or drive it, as swipely's {@code trail.body}. Freed with the trail. */
    public GelBody getBody() { return body; }

    /** {@code xs}' value at fractional index {@code f} of {@code n}, straight between its neighbours (swipely's {@code GooTrail.at}). */
    public static float at(float[] xs, int n, float f) {
        if (n <= 0) return 0f;
        int i0 = Math.max(0, Math.min((int) Math.floor(f), n - 1));
        int i1 = Math.min(i0 + 1, n - 1);
        float t = Math.max(0f, Math.min(f - i0, 1f));
        return xs[i0] + (xs[i1] - xs[i0]) * t;
    }

    @Override
    public void close() { handle.run(); }

    static final class C {
        private C() {}
        @CriticalNative static native void nPhysics(long h, boolean has);
        @CriticalNative static native boolean nStep(long h, int to, long now, float fingerItems, int rimLobes);
        @CriticalNative static native void nLiquidPush(long h, float flowAlong, float perItem, boolean hasPush, float angle, float dtS, int lobes);
        @CriticalNative static native void nCue(long h, int to, long now, long taps);
        @CriticalNative static native void nReset(long h);
        @CriticalNative static native float nTailR(long h, float r);
    }

    static final class J {
        private J() {}
        static native long nNew();
        static native void nFree(long h);
        @FastNative static native boolean nBind(long h, ByteBuffer io);
        static native long nBody(long h);
        static native void nPhysics(long h, boolean has);
        static native boolean nStep(long h, int to, long now, float fingerItems, int rimLobes);
        static native void nLiquidPush(long h, float flowAlong, float perItem, boolean hasPush, float angle, float dtS, int lobes);
        static native void nCue(long h, int to, long now, long taps);
        static native void nReset(long h);
        static native float nTailR(long h, float r);
    }
}
