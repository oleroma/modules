package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

/**
 * The frame's CPU parts (engine/rust {@code frame}, a port of swipely's {@code GlowMotion},
 * {@code EngineSleep}, {@code AnimQuality}, {@code InnerFx} and {@code Lamp}). One object holds what
 * animates the skin glow, the engine's sleep and the animation quality; their state is read back by
 * the getters with no call. The skin glow's shell and flare, the sleep's energy, the old settings'
 * conversions and the Lamp are static. Main thread only.
 */
public final class GelFrame implements AutoCloseable {
    private static final boolean FAST = Engine.fastCalls();
    private static final int BYTES = 96;

    /** How the liquid runs a frame ({@link #sleepFrame}). */
    public static final int ASLEEP = 0, IDLE = 1, AWAKE = 2;
    /** Animation quality modes ({@link #quality}); any other number is a mode swipely doesn't know. */
    public static final int BATTERY = 0, BALANCED = 1, SMOOTH = 2, CUSTOM = 3;

    private final ByteBuffer b;
    private final Handle handle;

    public GelFrame() {
        Engine.require();
        b = ByteBuffer.allocateDirect(BYTES).order(ByteOrder.nativeOrder());
        long h = J.nNew();
        handle = new Handle(h, Restart.FRAME, J::nFree);
        Cleanup.register(this, handle);
        if (!J.nBind(h, b)) throw new IllegalStateException("engine state buffer refused");
    }

    // ---- GlowMotion ----

    /** A new frame at {@code now} ms, the finger at ({@code fx}, {@code fy}) (NaN none), {@code hovered} its item (-1 none). */
    public void glowFrame(long now, float fx, float fy, long hovered) {
        if (FAST) C.nGlowFrame(handle.now(), now, fx, fy, hovered); else J.nGlowFrame(handle.now(), now, fx, fy, hovered);
    }

    /** Takes over from another GlowMotion: its last frame's time, frame count, hovered item and switches. */
    public void seed(long now, long frameId, long hovered, long switches) {
        if (FAST) C.nSeed(handle.now(), now, frameId, hovered, switches); else J.nSeed(handle.now(), now, frameId, hovered, switches);
    }

    public long frameId() { return b.getLong(0); }
    public long switches() { return b.getLong(8); }
    public long now() { return b.getLong(16); }
    public float x() { return b.getFloat(32); }
    public float y() { return b.getFloat(36); }
    public float dt() { return b.getFloat(40); }

    // ---- EngineSleep ----

    public int sleepFrame(long id, long now, boolean pushed, float energy, boolean drifts) {
        return FAST ? C.nSleepFrame(handle.now(), id, now, pushed, energy, drifts) : J.nSleepFrame(handle.now(), id, now, pushed, energy, drifts);
    }

    public boolean moved(float x, float y, float r) {
        return FAST ? C.nMoved(handle.now(), x, y, r) : J.nMoved(handle.now(), x, y, r);
    }

    public void input(long now) { if (FAST) C.nInput(handle.now(), now); else J.nInput(handle.now(), now); }
    public void skip(long id) { if (FAST) C.nSkip(handle.now(), id); else J.nSkip(handle.now(), id); }
    public boolean resumes(long id) { return FAST ? C.nResumes(handle.now(), id) : J.nResumes(handle.now(), id); }
    public void sleepReset() { if (FAST) C.nSleepReset(handle.now()); else J.nSleepReset(handle.now()); }

    public float level() { return b.getFloat(44); }
    public int sleepState() { return b.getInt(60); }

    // ---- AnimQuality ----

    /** Reads {@code mode}, and with {@link #CUSTOM} its sliders. */
    public void quality(int mode, int fpsCap, int liquidHz, int sparklePct, int cells) {
        if (FAST) C.nQuality(handle.now(), mode, fpsCap, liquidHz, sparklePct, cells);
        else J.nQuality(handle.now(), mode, fpsCap, liquidHz, sparklePct, cells);
    }

    public long liquidStepMs() { return b.getLong(24); }
    public float sparkles() { return b.getFloat(48); }
    public float idlePeriodMs() { return b.getFloat(52); }
    public float framePeriodMs() { return b.getFloat(56); }
    public int fpsCap() { return b.getInt(64); }
    public int liquidHz() { return b.getInt(68); }
    public int liquidCells() { return b.getInt(72); }
    public int rimLobes() { return b.getInt(76); }
    public boolean liquidRim() { return b.getInt(80) != 0; }
    public int idleFps() { return b.getInt(84); }

    @Override
    public void close() { handle.run(); }

    // ---- Plain functions ----

    public static float energy(float body, float stir, float flow, float fluidTop, boolean drifts) {
        return FAST ? C.nEnergy(body, stir, flow, fluidTop, drifts) : J.nEnergy(body, stir, flow, fluidTop, drifts);
    }
    /** The stir's share of the glow's flare. */
    public static float flare(boolean live, float energy) { return FAST ? C.nFlare(live, energy) : J.nFlare(live, energy); }
    /** A skin glow's strength this frame (InnerFx.gain), with the body's snap level and the stir's share. */
    public static float gain(float strength, float motion, float snap, float flare) {
        return FAST ? C.nGain(strength, motion, snap, flare) : J.nGain(strength, motion, snap, flare);
    }
    public static float thicknessNow(float thickness, float motion, float flare) {
        return FAST ? C.nThicknessNow(thickness, motion, flare) : J.nThicknessNow(thickness, motion, flare);
    }
    public static boolean animated(float motion, float snap, float flare) {
        return FAST ? C.nAnimated(motion, snap, flare) : J.nAnimated(motion, snap, flare);
    }
    public static float tau(float clarity) { return FAST ? C.nTau(clarity) : J.nTau(clarity); }
    public static float way(float cz, float h, float n) { return FAST ? C.nWay(cz, h, n) : J.nWay(cz, h, n); }
    public static float shellLight(float cz, float h, float k, float n) { return FAST ? C.nShellLight(cz, h, k, n) : J.nShellLight(cz, h, k, n); }
    public static float shellCover(float cz, float h, float k, float n) { return FAST ? C.nShellCover(cz, h, k, n) : J.nShellCover(cz, h, k, n); }
    public static float domeCos(float x) { return FAST ? C.nDomeCos(x) : J.nDomeCos(x); }
    public static int thicknessOf(int depthPct, int falloffPct) { return FAST ? C.nThicknessOf(depthPct, falloffPct) : J.nThicknessOf(depthPct, falloffPct); }
    public static int clarityOf(boolean additive, int falloffPct) { return FAST ? C.nClarityOf(additive, falloffPct) : J.nClarityOf(additive, falloffPct); }
    public static int glowOf(int strengthPct, int falloffPct, int lightAlpha, int top) {
        return FAST ? C.nGlowOf(strengthPct, falloffPct, lightAlpha, top) : J.nGlowOf(strengthPct, falloffPct, lightAlpha, top);
    }
    public static int falloffOf(int falloffPct, int hotPct) { return FAST ? C.nFalloffOf(falloffPct, hotPct) : J.nFalloffOf(falloffPct, hotPct); }
    public static int thicknessStep(int pm) { return FAST ? C.nThicknessStep(pm) : J.nThicknessStep(pm); }
    public static int pctOf(int alpha) { return FAST ? C.nPctOf(alpha) : J.nPctOf(alpha); }

    /** Lamp settings bits for {@link #lamp}'s {@code set}: which are set. */
    public static final int LAMP_ON = 1, LAMP_COLOR = 2, LAMP_PCT = 4, LAMP_DIRECTION = 8, LAMP_HEIGHT = 16, LAMP_AMBIENT = 32;

    /**
     * The Lamp from its settings ({@code set} says which are set) into {@code out} (at least 11):
     * strength, colour (its int bits as a float's), x, y, z, ambient, shadeX, shadeY, halfX, halfY, halfZ.
     */
    public static void lamp(int set, boolean on, int color, int pct, int direction, int height, int ambient, float[] out) {
        if (!J.nLamp(set, on, color, pct, direction, height, ambient, out)) throw new IllegalArgumentException("lamp out");
    }

    static final class C {
        private C() {}
        @CriticalNative static native void nGlowFrame(long h, long now, float fx, float fy, long hovered);
        @CriticalNative static native void nSeed(long h, long now, long frameId, long hovered, long switches);
        @CriticalNative static native int nSleepFrame(long h, long id, long now, boolean pushed, float energy, boolean drifts);
        @CriticalNative static native boolean nMoved(long h, float x, float y, float r);
        @CriticalNative static native void nInput(long h, long now);
        @CriticalNative static native void nSkip(long h, long id);
        @CriticalNative static native boolean nResumes(long h, long id);
        @CriticalNative static native void nSleepReset(long h);
        @CriticalNative static native void nQuality(long h, int mode, int fpsCap, int liquidHz, int sparklePct, int cells);
        @CriticalNative static native float nEnergy(float body, float stir, float flow, float fluidTop, boolean drifts);
        @CriticalNative static native float nFlare(boolean live, float energy);
        @CriticalNative static native float nGain(float strength, float motion, float snap, float flare);
        @CriticalNative static native float nThicknessNow(float thickness, float motion, float flare);
        @CriticalNative static native boolean nAnimated(float motion, float snap, float flare);
        @CriticalNative static native float nTau(float clarity);
        @CriticalNative static native float nWay(float cz, float h, float n);
        @CriticalNative static native float nShellLight(float cz, float h, float k, float n);
        @CriticalNative static native float nShellCover(float cz, float h, float k, float n);
        @CriticalNative static native float nDomeCos(float x);
        @CriticalNative static native int nThicknessOf(int depth, int falloff);
        @CriticalNative static native int nClarityOf(boolean additive, int falloff);
        @CriticalNative static native int nGlowOf(int strength, int falloff, int alpha, int top);
        @CriticalNative static native int nFalloffOf(int falloff, int hot);
        @CriticalNative static native int nThicknessStep(int pm);
        @CriticalNative static native int nPctOf(int alpha);
    }

    static final class J {
        private J() {}
        static native long nNew();
        static native void nFree(long h);
        @FastNative static native boolean nBind(long h, ByteBuffer io);
        static native boolean nLamp(int set, boolean on, int color, int pct, int direction, int height, int ambient, float[] out);
        static native void nGlowFrame(long h, long now, float fx, float fy, long hovered);
        static native void nSeed(long h, long now, long frameId, long hovered, long switches);
        static native int nSleepFrame(long h, long id, long now, boolean pushed, float energy, boolean drifts);
        static native boolean nMoved(long h, float x, float y, float r);
        static native void nInput(long h, long now);
        static native void nSkip(long h, long id);
        static native boolean nResumes(long h, long id);
        static native void nSleepReset(long h);
        static native void nQuality(long h, int mode, int fpsCap, int liquidHz, int sparklePct, int cells);
        static native float nEnergy(float body, float stir, float flow, float fluidTop, boolean drifts);
        static native float nFlare(boolean live, float energy);
        static native float nGain(float strength, float motion, float snap, float flare);
        static native float nThicknessNow(float thickness, float motion, float flare);
        static native boolean nAnimated(float motion, float snap, float flare);
        static native float nTau(float clarity);
        static native float nWay(float cz, float h, float n);
        static native float nShellLight(float cz, float h, float k, float n);
        static native float nShellCover(float cz, float h, float k, float n);
        static native float nDomeCos(float x);
        static native int nThicknessOf(int depth, int falloff);
        static native int nClarityOf(boolean additive, int falloff);
        static native int nGlowOf(int strength, int falloff, int alpha, int top);
        static native int nFalloffOf(int falloff, int hot);
        static native int nThicknessStep(int pm);
        static native int nPctOf(int alpha);
    }
}
