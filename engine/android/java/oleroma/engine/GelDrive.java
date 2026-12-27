package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;

/**
 * How the goo dot's body moves on screen, for the liquid inside it (engine/rust
 * {@code feedback::BodyDrive}, a port of swipely's {@code BodyDrive}): its velocity, and its
 * accelerations on a fixed clock ({@link #TICK}). {@link #unit}, {@link #flat} and {@link #angle} are
 * plain values the drawing sets for the liquid. Main thread only.
 */
public final class GelDrive implements AutoCloseable {
    public static final float TICK = 1f / 60f;
    /** The most ticks one {@link #take} hands over. */
    public static final int TAKE = 8;

    /** Px to one of the dot's radii; the body's squash as drawn and the way it lies, radians. */
    public float unit;
    public float flat;
    public float angle;

    private static final boolean FAST = Engine.fastCalls();
    private static final int SIZE = 4 + 2 * TAKE;

    private final FloatBuffer s;
    private final Handle handle;
    @SuppressWarnings("unused")
    private final ByteBuffer keep;

    public GelDrive() {
        Engine.require();
        ByteBuffer bytes = ByteBuffer.allocateDirect(SIZE * 4).order(ByteOrder.nativeOrder());
        s = bytes.asFloatBuffer();
        keep = bytes;
        long h = J.nNew();
        handle = new Handle(h, Restart.DRIVE, J::nFree);
        Cleanup.register(this, handle);
        if (!J.nBind(h, bytes)) throw new IllegalStateException("engine state buffer refused");
    }

    private long h() {
        return handle.now();
    }

    public float getVelX() { return s.get(0); }
    public float getVelY() { return s.get(1); }
    /** Ticks waiting to be read. */
    public int getPending() { return (int) s.get(2); }
    /** The frame it last moved in. */
    public long getFrame() { return FAST ? C.nFrame(h()) : J.nFrame(h()); }

    public void reset() {
        if (FAST) C.nReset(h()); else J.nReset(h());
    }

    /** The body moved ({@code mx}, {@code my}) px over {@code dt} s in frame {@code frameId}. */
    public void move(float mx, float my, float dt, long frameId) {
        if (FAST) C.nMove(h(), mx, my, dt, frameId); else J.nMove(h(), mx, my, dt, frameId);
    }

    /** Throws the waiting ticks away. */
    public void drop() {
        if (FAST) C.nDrop(h()); else J.nDrop(h());
    }

    /** As swipely's {@code BodyDrive.take}: the waiting ticks' accelerations into the arrays from {@code n}; the new count. */
    public int take(float[] outX, float[] outY, int n) {
        int k = n;
        while (true) {
            int room = Math.min(TAKE, Math.min(outX.length, outY.length) - k);
            if (room <= 0) return k;
            int got = FAST ? C.nTake(h(), room) : J.nTake(h(), room);
            for (int i = 0; i < got; i++) {
                outX[k + i] = s.get(4 + 2 * i);
                outY[k + i] = s.get(5 + 2 * i);
            }
            k += got;
            if (got < room) return k;
        }
    }

    @Override
    public void close() { handle.run(); }

    static final class C {
        private C() {}
        @CriticalNative static native void nReset(long h);
        @CriticalNative static native void nMove(long h, float mx, float my, float dt, long frame);
        @CriticalNative static native void nDrop(long h);
        @CriticalNative static native int nTake(long h, int room);
        @CriticalNative static native long nFrame(long h);
    }

    static final class J {
        private J() {}
        static native long nNew();
        static native void nFree(long h);
        @FastNative static native boolean nBind(long h, ByteBuffer io);
        static native void nReset(long h);
        static native void nMove(long h, float mx, float my, float dt, long frame);
        static native void nDrop(long h);
        static native int nTake(long h, int room);
        static native long nFrame(long h);
    }
}
