package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;

/**
 * The live synth's mixer (engine/rust {@code sound::SynthMixer}, a port of swipely's {@code SynthMixer}):
 * notes struck by {@link #start} after their patch is written ({@link #put}, {@link #putInt}), the
 * engine's signals and events followed, a block at a time mixed by {@link #render} and read back by
 * {@link #out}. Signals, parameters, triggers, curves and instruments are numbers, in the order of
 * swipely's {@code IDS} lists. One thread feeds it; a {@link GelOut} may mix it on the phone's audio thread.
 */
public final class GelMixer implements AutoCloseable {
    private static final boolean FAST = Engine.fastCalls();
    private static final int IN = 38;

    /** A struck note's slots ({@code Patch}'s fields); those marked int are written with {@link #putInt}. */
    public static final int INSTRUMENT = 0, HZ = 1, LEVEL = 2, PAN = 3, SHARP = 4, RING = 5, BODY = 6, DELAY_MS = 7,
        VARY = 8, SEED = 9, ATTACK_MS = 10, HOLD = 11, RELEASE_MS = 12, GLIDE_FROM_HZ = 13, GLIDE_MS = 14,
        WOB_DEPTH = 15, WOB_HZ = 16, WOB_SETTLE_MS = 17, WOB_OVERSHOOT = 18, WOB_SQUASH = 19, WOB_RING_MS = 20,
        WOB_ALONE = 21, REVERB = 22, RING_K = 23, BODY_K = 24, SOURCE = 25, KICK = 26, SIZE = 27, PLACE = 28,
        VISCOSITY = 29, SETTLE_MS = 30, LIQUID_HOLD = 31,
        /** A built sound's tone (instrument "built"): partials (int), tilt, hollow, stretch, damping, noise, 0..1. */
        TONE_PARTIALS = 32, TONE_TILT = 33, TONE_HOLLOW = 34, TONE_STRETCH = 35, TONE_DAMPING = 36, TONE_NOISE = 37;

    /** The block's length, frames. */
    public final int block;
    private final FloatBuffer s;
    private final IntBuffer ints;
    private final Handle handle;
    @SuppressWarnings("unused")
    private final ByteBuffer keep;

    /** A mixer mixing {@code block} frames at a time (at most 256). */
    public GelMixer(int block) {
        Engine.require();
        if (block < 1 || block > 256) throw new IllegalArgumentException("block " + block);
        this.block = block;
        ByteBuffer bytes = ByteBuffer.allocateDirect((IN + 2 * block) * 4).order(ByteOrder.nativeOrder());
        s = bytes.asFloatBuffer();
        ints = bytes.asIntBuffer();
        keep = bytes;
        long h = J.nNew(block);
        handle = new Handle(h, J::nFree);
        Cleanup.register(this, handle);
        if (!J.nBind(h, bytes)) throw new IllegalStateException("engine state buffer refused");
    }

    /** The native mixer, for the stream that plays it ({@link GelOut}). */
    long handle() { return handle.h; }

    /** A note's slot. */
    public void put(int slot, float v) { s.put(slot, v); }
    public void putInt(int slot, int v) { ints.put(slot, v); }

    /** Strikes the note written into the slots. */
    public void start() {
        if (FAST) C.nStart(handle.h); else J.nStart(handle.h);
    }

    /** The engine's signals ({@code FeedbackSignals}' 20) of a frame {@code ageS} seconds old. */
    public void follow(float[] signals, float ageS) {
        for (int i = 0; i < 20; i++) s.put(i, signals[i]);
        if (FAST) C.nFollow(handle.h, ageS); else J.nFollow(handle.h, ageS);
    }

    /**
     * The mix's settings ({@code SynthMixer}'s maxVoices, room, stereo, volume, and the goo's
     * viscosity and settling for its sounds' effects): they hold until set again.
     */
    public void settings(int maxVoices, float room, float stereo, float volume, float viscosity, float settleMs) {
        if (FAST) C.nSettings(handle.h, maxVoices, room, stereo, volume, viscosity, settleMs);
        else J.nSettings(handle.h, maxVoices, room, stereo, volume, viscosity, settleMs);
    }

    /** One block, the voices' brightness opened {@code filterK} of the way; true while anything sounds. */
    public boolean render(float filterK) {
        return FAST ? C.nRender(handle.h, filterK) : J.nRender(handle.h, filterK);
    }

    /** The last block, stereo interleaved, into {@code dest} (at least 2 * block). */
    public void out(float[] dest) {
        FloatBuffer b = s.duplicate();
        b.position(IN);
        b.get(dest, 0, 2 * block);
    }

    public void event(int kind, float delayMs, float size, float way) {
        if (FAST) C.nEvent(handle.h, kind, delayMs, size, way); else J.nEvent(handle.h, kind, delayMs, size, way);
    }

    public void pulse(int k, float delayMs, float size) {
        if (FAST) C.nPulse(handle.h, k, delayMs, size); else J.nPulse(handle.h, k, delayMs, size);
    }

    public void liquid(float energy, float flow, float side) {
        if (FAST) C.nLiquid(handle.h, energy, flow, side); else J.nLiquid(handle.h, energy, flow, side);
    }

    public void churn(float eddies, float shear) {
        if (FAST) C.nChurn(handle.h, eddies, shear); else J.nChurn(handle.h, eddies, shear);
    }

    public void releaseHeld() {
        if (FAST) C.nReleaseHeld(handle.h); else J.nReleaseHeld(handle.h);
    }

    public void reset() {
        if (FAST) C.nReset(handle.h); else J.nReset(handle.h);
    }

    /** Where the mix plays: headphones and other full-range outputs, or the phone's own speaker. */
    public static final int FULL_RANGE = 0, PHONE_SPEAKER = 1;

    /** Plays to {@code output} ({@link #FULL_RANGE} or {@link #PHONE_SPEAKER}): on the speaker what it can't play is cut. */
    public void output(int output) {
        if (FAST) C.nOutput(handle.h, output); else J.nOutput(handle.h, output);
    }

    /**
     * A new bank: the click's effects (a count, then six numbers each: signal, param, amount, curve,
     * smooth, fade ms), then the sounds (a count, then each sound's 18: on, trigger, instrument, hz,
     * sharp, ring, body, attack, release, glide, glide ms, level, reverb, vary, pentatonic, chance,
     * gap, gate; then its effects as the click's). False when they don't add up.
     */
    public boolean bank(int[] data) { return J.nBank(handle.h, data); }

    @Override
    public void close() { handle.run(); }

    /** The slots a note takes ({@link #renderOffline}, {@link #lengthMs}): one float each, ints as their bits. */
    public static final int SLOTS = IN;

    /**
     * A note alone, rendered offline ({@code VoiceRender.renderOffline}): {@code patch} holds its
     * {@link #SLOTS} slots (ints as {@link Float#intBitsToFloat}), {@code ms} its length. Mono,
     * unnormalised.
     */
    public static float[] renderOffline(float[] patch, float ms) {
        Engine.require();
        float[] o = J.nRenderOffline(patch, ms);
        if (o == null) throw new IllegalArgumentException("patch needs " + SLOTS + " slots");
        return o;
    }

    /** How long the note sounds, ms ({@code VoiceRender.lengthMs}). */
    public static float lengthMs(float[] patch) {
        Engine.require();
        float l = J.nLengthMs(patch);
        if (l < 0f) throw new IllegalArgumentException("patch needs " + SLOTS + " slots");
        return l;
    }

    static final class C {
        private C() {}
        @CriticalNative static native void nStart(long h);
        @CriticalNative static native void nFollow(long h, float ageS);
        @CriticalNative static native void nSettings(long h, int maxVoices, float room, float stereo, float volume, float viscosity, float settleMs);
        @CriticalNative static native boolean nRender(long h, float filterK);
        @CriticalNative static native void nEvent(long h, int kind, float delayMs, float size, float way);
        @CriticalNative static native void nPulse(long h, int k, float delayMs, float size);
        @CriticalNative static native void nLiquid(long h, float energy, float flow, float side);
        @CriticalNative static native void nChurn(long h, float eddies, float shear);
        @CriticalNative static native void nReleaseHeld(long h);
        @CriticalNative static native void nReset(long h);
        @CriticalNative static native void nOutput(long h, int output);
    }

    static final class J {
        private J() {}
        static native long nNew(int block);
        static native void nFree(long h);
        @FastNative static native boolean nBind(long h, ByteBuffer io);
        static native boolean nBank(long h, int[] data);
        static native float[] nRenderOffline(float[] patch, float ms);
        static native float nLengthMs(float[] patch);
        static native void nStart(long h);
        static native void nFollow(long h, float ageS);
        static native void nSettings(long h, int maxVoices, float room, float stereo, float volume, float viscosity, float settleMs);
        static native boolean nRender(long h, float filterK);
        static native void nEvent(long h, int kind, float delayMs, float size, float way);
        static native void nPulse(long h, int k, float delayMs, float size);
        static native void nLiquid(long h, float energy, float flow, float side);
        static native void nChurn(long h, float eddies, float shear);
        static native void nReleaseHeld(long h);
        static native void nReset(long h);
        static native void nOutput(long h, int output);
    }
}
