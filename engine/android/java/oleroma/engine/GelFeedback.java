package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;

/**
 * The frame clock, the finger, the signals the sound reads and the snap events (engine/rust
 * {@code feedback::Feedback}, a port of swipely's {@code FeedbackEngine}, its {@code FingerState},
 * {@code FeedbackSignals} and {@code FeedbackEvents}). swipely's is one object; here the app holds
 * one. Its signals and events are plain values: the app hands them on to its audio thread. Main
 * thread only.
 *
 * <p>{@link #bind} takes a {@link GelBody} (or a trail's body view): the body must stay open until the
 * frame's {@link #endFrame}, which reads it.
 */
public final class GelFeedback implements AutoCloseable {
    /** The signals' places, as swipely's {@code FeedbackSignals}. */
    public static final int TIME = 0, AWAKE = 1, CORE = 2, CORE_VEL = 3, RIM = 4, RIM_VEL = 5, HZ = 6, SETTLE_MS = 7,
        KICKS = 8, WAY = 9, GAIN = 10, ENERGY = 11, FLOW = 12, SPIN = 13, SIDE = 14, FINGER = 15, DOT_X = 16,
        CORE_HZ = 17, EDDIES = 18, SHEAR = 19, N = 20;
    public static final int TIME_WRAP = 1 << 20;
    /** The events' kinds, as swipely's {@code FeedbackEvents}. */
    public static final int SNAP = 1, LANDING = 2, RIM_EVENT = 3, GLINT = 4, WALL = 5;
    public static final float EVENT_MIN = 0.05f;
    public static final int RIM_EVENTS = 3;
    /** The most events one frame gives (a snap foretells 1 + 1 + {@link #RIM_EVENTS}). */
    public static final int EVENT_SLOTS = 8;

    private static final boolean FAST = Engine.fastCalls();
    private static final int DT = N, VX = N + 1, VY = N + 2, SPEED = N + 3, ITEMS = N + 4, DOWN = N + 5, X = N + 6,
        Y = N + 7, EVENTS = N + 8, SIZE = EVENTS + 1 + 4 * EVENT_SLOTS;

    private final FloatBuffer s;
    private final Handle handle;
    @SuppressWarnings("unused")
    private final ByteBuffer keep;
    private long frameMs;
    private long frameId;

    public GelFeedback() {
        Engine.require();
        ByteBuffer bytes = ByteBuffer.allocateDirect(SIZE * 4).order(ByteOrder.nativeOrder());
        s = bytes.asFloatBuffer();
        keep = bytes;
        long h = J.nNew();
        handle = new Handle(h, Restart.FEEDBACK, J::nFree);
        Cleanup.register(this, handle);
        if (!J.nBindBuffer(h, bytes)) throw new IllegalStateException("engine state buffer refused");
    }

    private long h() {
        return handle.now();
    }

    /** A touch sample at {@code t}, ms ({@code FingerState.add}). */
    public void fingerAdd(long t, float x, float y) {
        if (FAST) C.nFinger(h(), t, x, y); else J.nFinger(h(), t, x, y);
    }

    /** The finger lifted ({@code FingerState.reset}). */
    public void fingerReset() {
        if (FAST) C.nLift(h()); else J.nLift(h());
    }

    public void rowStep(float dx, float dy) {
        if (FAST) C.nRow(h(), dx, dy); else J.nRow(h(), dx, dy);
    }

    /** Where the frame's goo dot is across the screen, px (NaN none). */
    public void setDotX(float x) {
        if (FAST) C.nDot(h(), x); else J.nDot(h(), x);
    }

    public void beginFrame(long now) {
        if (FAST) C.nBegin(h(), now); else J.nBegin(h(), now);
        frameMs = now;
        frameId++;
    }

    /** The gel body the frame's liquid rides in: the first one bound a frame. */
    public void bind(GelBody b) {
        long bh = b.h();
        if (FAST) C.nBind(h(), bh); else J.nBind(h(), bh);
    }

    /** The frame is drawn: the signals are written and its events ({@link #eventCount}) worked out. */
    public int endFrame(float energy, float flow, float spin, float side, float eddies, float shear) {
        return FAST ? C.nEnd(h(), energy, flow, spin, side, eddies, shear) : J.nEnd(h(), energy, flow, spin, side, eddies, shear);
    }

    /** The menu is gone: nothing rings, the liquid is calm, no finger. Its events as {@link #endFrame}'s. */
    public int sleep() {
        return FAST ? C.nSleep(h()) : J.nSleep(h());
    }

    public long getFrameMs() { return frameMs; }
    public long getFrameId() { return frameId; }
    public float getDtMs() { return s.get(DT); }
    public float signal(int i) { return s.get(i); }
    /** The signals into {@code out} (at least {@link #N}). */
    public void signals(float[] out) {
        for (int i = 0; i < N; i++) out[i] = s.get(i);
    }
    public float getFingerVx() { return s.get(VX); }
    public float getFingerVy() { return s.get(VY); }
    public float getFingerSpeed() { return s.get(SPEED); }
    public boolean getFingerDown() { return s.get(DOWN) != 0f; }
    public float getFingerX() { return s.get(X); }
    public float getFingerY() { return s.get(Y); }
    /** How fast the finger moves along the goo dot's row, items a second; NaN when not known. */
    public float fingerItems() { return s.get(ITEMS); }

    /** The last {@link #endFrame}'s events. */
    public int eventCount() { return (int) s.get(EVENTS); }
    public int eventKind(int i) { return (int) s.get(EVENTS + 1 + 4 * i); }
    public long eventTimeMs(int i) { return frameMs + (long) s.get(EVENTS + 2 + 4 * i); }
    public float eventSize(int i) { return s.get(EVENTS + 3 + 4 * i); }
    public float eventWay(int i) { return s.get(EVENTS + 4 + 4 * i); }

    @Override
    public void close() { handle.run(); }

    static final class C {
        private C() {}
        @CriticalNative static native void nFinger(long h, long t, float x, float y);
        @CriticalNative static native void nLift(long h);
        @CriticalNative static native void nRow(long h, float dx, float dy);
        @CriticalNative static native void nDot(long h, float x);
        @CriticalNative static native void nBegin(long h, long now);
        @CriticalNative static native void nBind(long h, long body);
        @CriticalNative static native int nEnd(long h, float energy, float flow, float spin, float side, float eddies, float shear);
        @CriticalNative static native int nSleep(long h);
        @CriticalNative static native long nFrameMs(long h);
        @CriticalNative static native long nFrameId(long h);
    }

    static final class J {
        private J() {}
        static native long nNew();
        static native void nFree(long h);
        @FastNative static native boolean nBindBuffer(long h, ByteBuffer io);
        static native void nFinger(long h, long t, float x, float y);
        static native void nLift(long h);
        static native void nRow(long h, float dx, float dy);
        static native void nDot(long h, float x);
        static native void nBegin(long h, long now);
        static native void nBind(long h, long body);
        static native int nEnd(long h, float energy, float flow, float spin, float side, float eddies, float shear);
        static native int nSleep(long h);
        static native long nFrameMs(long h);
        static native long nFrameId(long h);
    }
}
