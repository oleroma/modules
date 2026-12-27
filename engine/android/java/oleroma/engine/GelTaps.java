package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;

/**
 * Bounce taps: the goo dot's bounce, felt (engine/rust {@code taps::BounceTaps}, a port of swipely's
 * {@code BounceTaps}). swipely's is one object; here the app holds one (or more) of these, which
 * {@link GelTrail#cue} fills and {@link #take} empties. The static methods are swipely's plain maths.
 * Main thread only, as swipely's.
 */
public final class GelTaps implements AutoCloseable {
    public static final int MAX = 3;
    public static final float FELT = 0.06f;
    public static final float FIRST_MS = 30f;
    public static final float LAST_MS = 900f;
    public static final float TOP = 1.5f;
    public static final long CUE_MS = 50L;

    private static final boolean FAST = Engine.fastCalls();
    private static final int SIZE = 1 + 2 * MAX;

    private final FloatBuffer s;
    private final Handle handle;
    @SuppressWarnings("unused")
    private final ByteBuffer keep;

    public GelTaps() {
        Engine.require();
        ByteBuffer bytes = ByteBuffer.allocateDirect(SIZE * 4).order(ByteOrder.nativeOrder());
        s = bytes.asFloatBuffer();
        keep = bytes;
        long h = J.nNew();
        handle = new Handle(h, Restart.TAPS, J::nFree);
        Cleanup.register(this, handle);
        if (!J.nBind(h, bytes)) throw new IllegalStateException("engine state buffer refused");
    }

    long h() {
        return handle.now();
    }

    /** swipely's {@code BounceTaps.cue}. */
    public void cue(long now, float x, float v, float hz, float settleMs, float kick, float carry, float top) {
        if (FAST) C.nCue(h(), now, x, v, hz, settleMs, kick, carry, top); else J.nCue(h(), now, x, v, hz, settleMs, kick, carry, top);
    }

    /** No taps go with the next tick. */
    public void clear() {
        if (FAST) C.nClear(h()); else J.nClear(h());
    }

    /** swipely's {@code BounceTaps.take}: the taps for the tick playing at {@code now}, into the arrays; how many. */
    public int take(long now, float follow, float[] outMs, float[] outLevel) {
        int n = FAST ? C.nTake(h(), now, follow) : J.nTake(h(), now, follow);
        return copy(n, outMs, outLevel);
    }

    private int copy(int n, float[] outMs, float[] outLevel) {
        n = Math.min(n, Math.min(outMs.length, outLevel.length));
        for (int i = 0; i < n; i++) {
            outMs[i] = s.get(1 + 2 * i);
            outLevel[i] = s.get(2 + 2 * i);
        }
        return n;
    }

    private static GelTaps scratch;

    /** swipely's {@code BounceTaps.plan} (main thread only). */
    public static int plan(float x, float v, float hz, float settleMs, float follow, boolean snapped, float[] outMs, float[] outLevel) {
        GelTaps t = scratch;
        if (t == null) scratch = t = new GelTaps();
        int n = FAST ? C.nPlan(t.h(), x, v, hz, settleMs, follow, snapped) : J.nPlan(t.h(), x, v, hz, settleMs, follow, snapped);
        return t.copy(n, outMs, outLevel);
    }

    /** swipely's {@code BounceTaps.kicked}. */
    public static float kicked(float x, float v, float hz, float kick, float top) {
        return FAST ? C.nKicked(x, v, hz, kick, top) : J.nKicked(x, v, hz, kick, top);
    }

    public static float kicked(float x, float v, float hz, float kick) {
        return kicked(x, v, hz, kick, GelBody.MAX_SWING);
    }

    /** swipely's {@code BounceTaps.lengthMs}. */
    public static float lengthMs(int n, float[] atMs, float eachMs) {
        return n <= 0 ? 0f : atMs[n - 1] + eachMs;
    }

    /** swipely's {@code BounceTaps.mix}, into {@code amps} (once a tick: through ordinary JNI). */
    public static void mix(int[] amps, int stepMs, int n, float[] atMs, float[] level, float eachMs, float attackMs, float decayMs, float k) {
        Engine.require();
        J.nMix(amps, stepMs, n, atMs, level, eachMs, attackMs, decayMs, k);
    }

    @Override
    public void close() { handle.run(); }

    static final class C {
        private C() {}
        @CriticalNative static native void nCue(long h, long now, float x, float v, float hz, float settleMs, float kick, float carry, float top);
        @CriticalNative static native void nClear(long h);
        @CriticalNative static native int nTake(long h, long now, float follow);
        @CriticalNative static native int nPlan(long h, float x, float v, float hz, float settleMs, float follow, boolean snapped);
        @CriticalNative static native float nKicked(float x, float v, float hz, float kick, float top);
    }

    static final class J {
        private J() {}
        static native long nNew();
        static native void nFree(long h);
        @FastNative static native boolean nBind(long h, ByteBuffer io);
        static native void nCue(long h, long now, float x, float v, float hz, float settleMs, float kick, float carry, float top);
        static native void nClear(long h);
        static native int nTake(long h, long now, float follow);
        static native int nPlan(long h, float x, float v, float hz, float settleMs, float follow, boolean snapped);
        static native float nKicked(float x, float v, float hz, float kick, float top);
        static native void nMix(int[] amps, int stepMs, int n, float[] atMs, float[] level, float eachMs, float attackMs, float decayMs, float k);
    }
}
