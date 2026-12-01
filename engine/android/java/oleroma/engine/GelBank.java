package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;

/**
 * The sound bank v2 mixer (engine/rust {@code bank::mixer::BankMixer}, engine/spec/sound/SLOTS.md):
 * each sound a source (Synth, Body modes, Liquid noise, Particles), an envelope and slots that the
 * sim's drivers plug into. Banks go in as JSON ({@link #bank}: v2, or a v1 {@code SoundBank} carried
 * over). It follows the engine as {@link GelMixer} does, plus the gel body's modes ({@link #modes})
 * and the menu moments ({@link #menu}); the click's notes come in through {@link #click}. One thread
 * only (the audio thread), except the static {@link #carry} and {@link #normal}.
 */
public final class GelBank implements AutoCloseable {
    private static final boolean FAST = Engine.fastCalls();
    private static final int IN = 32;

    /** Menu moments: an item picked, into an item, an action runs. */
    public static final int PICK = 0, OPEN = 1, RUN = 2;

    /** The block's length, frames. */
    public final int block;
    private final FloatBuffer s;
    private final IntBuffer ints;
    private final Handle handle;
    @SuppressWarnings("unused")
    private final ByteBuffer keep;

    /** A mixer mixing {@code block} frames at a time (at most 256). */
    public GelBank(int block) {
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

    /** A click note's slot, as {@link GelMixer#put} (the same slot numbers). */
    public void put(int slot, float v) { s.put(slot, v); }
    public void putInt(int slot, int v) { ints.put(slot, v); }

    /**
     * Plays the click note written into the slots on menu moment {@code kind}, as the bank's click
     * sound; its voice, or -1 when the bank's click is off for that moment.
     */
    public int click(int kind) {
        return FAST ? C.nClick(handle.h, kind) : J.nClick(handle.h, kind);
    }

    /** A menu moment: the bank's sounds struck by it play. {@code size} 0..1, {@code place} -1..1. */
    public void menu(int kind, float size, float kick, float place) {
        if (FAST) C.nMenu(handle.h, kind, size, kick, place); else J.nMenu(handle.h, kind, size, kick, place);
    }

    /** The engine's signals ({@code FeedbackSignals}' 20) of a frame {@code ageS} seconds old. */
    public void follow(float[] signals, float ageS) {
        for (int i = 0; i < 20; i++) s.put(i, signals[i]);
        if (FAST) C.nFollow(handle.h, ageS); else J.nFollow(handle.h, ageS);
    }

    /** The gel body's modes: amplitude, Hz, for core, rim, three lobes, four lobes, breathing. */
    public void modes(float[] modes) {
        for (int i = 0; i < 10; i++) s.put(i, modes[i]);
        if (FAST) C.nModes(handle.h); else J.nModes(handle.h);
    }

    /** The modes of {@code body}, read from it directly. */
    public void modes(GelBody body) {
        if (FAST) C.nBodyModes(handle.h, body.h()); else J.nBodyModes(handle.h, body.h());
    }

    public void settings(int maxVoices, float room, float stereo, float volume, float viscosity, float settleMs) {
        if (FAST) C.nSettings(handle.h, maxVoices, room, stereo, volume, viscosity, settleMs);
        else J.nSettings(handle.h, maxVoices, room, stereo, volume, viscosity, settleMs);
    }

    /** One block, the synth voices' brightness opened {@code filterK} of the way; true while anything sounds. */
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

    /** A new bank, as saved (v2, or v1 carried over); false, and the old one kept, when it can't be read. */
    public boolean bank(String json) { return J.nBank(handle.h, json); }

    /**
     * A v1 bank as saved ({@code SoundBank.toJson}) carried over to v2 JSON, the click on each menu
     * moment as {@code sound_on_pick}, {@code _open} and {@code _run} say; null when it can't be read.
     */
    public static String carry(String v1, boolean pick, boolean open, boolean run) {
        Engine.require();
        return J.nCarry(v1, pick, open, run);
    }

    /** A bank as saved (v2, or v1 carried over) written back as v2 JSON; null when it can't be read. */
    public static String normal(String json) {
        Engine.require();
        return J.nNormal(json);
    }

    /** The default bank (Body modes, Liquid noise, Particles and the click) as v2 JSON. */
    public static String presets() {
        Engine.require();
        return J.nPresets();
    }

    @Override
    public void close() { handle.run(); }

    static final class C {
        private C() {}
        @CriticalNative static native int nClick(long h, int kind);
        @CriticalNative static native void nFollow(long h, float ageS);
        @CriticalNative static native void nModes(long h);
        @CriticalNative static native void nBodyModes(long h, long body);
        @CriticalNative static native void nSettings(long h, int maxVoices, float room, float stereo, float volume, float viscosity, float settleMs);
        @CriticalNative static native boolean nRender(long h, float filterK);
        @CriticalNative static native void nEvent(long h, int kind, float delayMs, float size, float way);
        @CriticalNative static native void nMenu(long h, int kind, float size, float kick, float place);
        @CriticalNative static native void nLiquid(long h, float energy, float flow, float side);
        @CriticalNative static native void nChurn(long h, float eddies, float shear);
        @CriticalNative static native void nReleaseHeld(long h);
        @CriticalNative static native void nReset(long h);
    }

    static final class J {
        private J() {}
        static native long nNew(int block);
        static native void nFree(long h);
        @FastNative static native boolean nBind(long h, ByteBuffer io);
        static native boolean nBank(long h, String json);
        static native String nCarry(String v1, boolean pick, boolean open, boolean run);
        static native String nNormal(String json);
        static native String nPresets();
        static native int nClick(long h, int kind);
        static native void nFollow(long h, float ageS);
        static native void nModes(long h);
        static native void nBodyModes(long h, long body);
        static native void nSettings(long h, int maxVoices, float room, float stereo, float volume, float viscosity, float settleMs);
        static native boolean nRender(long h, float filterK);
        static native void nEvent(long h, int kind, float delayMs, float size, float way);
        static native void nMenu(long h, int kind, float size, float kick, float place);
        static native void nLiquid(long h, float energy, float flow, float side);
        static native void nChurn(long h, float eddies, float shear);
        static native void nReleaseHeld(long h);
        static native void nReset(long h);
    }
}
