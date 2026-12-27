package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;

/**
 * The goo dot's surface liquid (engine/rust {@code slosh::Slosh}, a port of swipely's {@code Slosh}):
 * stepped a frame at a time ({@link #step}), its state read back by the getters. Main thread only.
 */
public final class GelSlosh implements AutoCloseable {
    private static final boolean FAST = Engine.fastCalls();
    private static final int IN = 22, OUT = 25;

    private final FloatBuffer s;
    private final Handle handle;
    @SuppressWarnings("unused")
    private final ByteBuffer keep;

    /** A liquid whose drift wanders as {@code java.util.Random(seed)}'s gaussians (swipely's: 11). */
    public GelSlosh(long seed) {
        Engine.require();
        ByteBuffer bytes = ByteBuffer.allocateDirect((IN + OUT) * 4).order(ByteOrder.nativeOrder());
        s = bytes.asFloatBuffer();
        keep = bytes;
        long h = J.nNew(seed);
        handle = new Handle(h, Restart.SLOSH, J::nFree);
        Cleanup.register(this, handle);
        if (!J.nBind(h, bytes)) throw new IllegalStateException("engine state buffer refused");
    }

    public GelSlosh() { this(11L); }

    /**
     * One frame of {@code dtMs} ms ({@code Slosh.step}): the motion's settings (slosh, settleMs, curve,
     * inertiaMs, drift, turbulence, finer, drive, squash), the body's and finger's velocities, surface
     * sizes a second, the item changes so far, the grid liquid's measured state when {@code gridOn},
     * and the body's squash and the way it lies.
     */
    public void step(float slosh, float settleMs, float curve, float inertiaMs, float drift, float turbulence, float finer,
                     float drive, float squash, float bodyVx, float bodyVy, float fingerVx, float fingerVy, long switches,
                     float dtMs, boolean withNoise, boolean gridOn, float gridFlowX, float gridFlowY, float gridSpin,
                     float gridKinetic, float flat, float angle) {
        FloatBuffer b = s;
        b.put(0, slosh); b.put(1, settleMs); b.put(2, curve); b.put(3, inertiaMs); b.put(4, drift); b.put(5, turbulence);
        b.put(6, finer); b.put(7, drive); b.put(8, squash);
        b.put(9, bodyVx); b.put(10, bodyVy); b.put(11, fingerVx); b.put(12, fingerVy); b.put(13, dtMs);
        b.put(14, withNoise ? 1f : 0f); b.put(15, gridOn ? 1f : 0f);
        b.put(16, gridFlowX); b.put(17, gridFlowY); b.put(18, gridSpin); b.put(19, gridKinetic);
        b.put(20, flat); b.put(21, angle);
        if (FAST) C.nStep(handle.now(), switches); else J.nStep(handle.now(), switches);
    }

    public float getEnergy() { return s.get(IN); }
    public float getDriftX() { return s.get(IN + 1); }
    public float getDriftY() { return s.get(IN + 2); }
    public float getDriftWay() { return s.get(IN + 3); }
    public float getClock() { return s.get(IN + 4); }
    public float getSlipX() { return s.get(IN + 5); }
    public float getSlipY() { return s.get(IN + 6); }
    public float getSpin() { return s.get(IN + 7); }
    public float getVelX() { return s.get(IN + 8); }
    public float getVelY() { return s.get(IN + 9); }
    public float getFlowX() { return s.get(IN + 10); }
    public float getFlowY() { return s.get(IN + 11); }
    public float getOffsetX() { return s.get(IN + 12); }
    public float getOffsetY() { return s.get(IN + 13); }
    public float getTime() { return s.get(IN + 14); }
    public float getWarp() { return s.get(IN + 15); }
    public float getZoom() { return s.get(IN + 16); }
    public float getM00() { return s.get(IN + 17); }
    public float getM01() { return s.get(IN + 18); }
    public float getM10() { return s.get(IN + 19); }
    public float getM11() { return s.get(IN + 20); }
    public float getW1x() { return s.get(IN + 21); }
    public float getW1y() { return s.get(IN + 22); }
    public float getW2x() { return s.get(IN + 23); }
    public float getW2y() { return s.get(IN + 24); }

    @Override
    public void close() { handle.run(); }

    static final class C {
        private C() {}
        @CriticalNative static native void nStep(long h, long switches);
    }

    static final class J {
        private J() {}
        static native long nNew(long seed);
        static native void nFree(long h);
        @FastNative static native boolean nBind(long h, ByteBuffer io);
        static native void nStep(long h, long switches);
    }
}
