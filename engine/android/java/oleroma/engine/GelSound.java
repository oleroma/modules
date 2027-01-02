package oleroma.engine;

import android.content.Context;
import android.media.AudioAttributes;
import android.media.AudioDeviceCallback;
import android.media.AudioDeviceInfo;
import android.media.AudioManager;
import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;

/**
 * The app's whole sound (engine/rust {@code play::Player} over {@code sound::SynthMixer}): the app hands
 * over its settings as JSON ({@link #setup}, an item's own with {@link #look}; engine/spec/sound/SETUP.md)
 * and says what happens: a menu moment ({@link #click}, after its place is written with {@link #at}),
 * each frame's signals ({@link #follow}) and events ({@link #event}). The engine plays it on Android's
 * real-time audio stream, which it opens whenever there is something to play and closes after two
 * seconds of silence, both on a thread of its own: no call waits for it.
 * It also gives a click's shape for the vibration ({@link #pulses}) and the click drawn for the
 * settings ({@link #wave}, {@link #pitch}). Any thread may call; a click's place and a frame's
 * signals are each written by one thread at a time.
 */
public final class GelSound implements AutoCloseable {
    private static final boolean FAST = Engine.fastCalls();

    /** The app's moments ({@link #click}). */
    public static final int PICK = 0, RUN = 1, OPEN = 2;
    /** Where the mix plays ({@link #output}). */
    public static final int FULL_RANGE = 0, PHONE_SPEAKER = 1;
    /** No item settings of its own ({@link #click}, {@link #pulses}). */
    public static final int NO_LOOK = -1;

    /** A click's slots. */
    private static final int INDEX = 0, COUNT = 1, KEY = 2, HAS_KEY = 3, NOTE = 4, HAS_NOTE = 5, GOO = 6, GOO_HZ = 7,
        GOO_SETTLE_MS = 8, GOO_DAMP = 9, KICK = 10, SPEED = 11, X = 12, YS = 13;
    /** The most item ys a click's place holds. */
    public static final int MOST_YS = 256;
    private static final int CLICK_N = YS + 1 + MOST_YS;
    /** The frame's signals ({@code GelFeedback}'s twenty), then the status. */
    private static final int SIGNALS = CLICK_N;
    public static final int SIGNALS_N = 20;
    private static final int IN = SIGNALS + SIGNALS_N;

    /** The stream's status ({@link #status}). */
    public static final int OPEN_NOW = 0, PERFORMANCE = 1, SHARING = 2, BURST = 3, BUFFER = 4, CAPACITY = 5, RAN_DRY = 6,
        COST_US = 7, LATE_MS = 8;
    private static final int STATUS_N = 9;
    /** Its performance mode when it is the low-latency one, and its sharing mode when exclusive. */
    public static final int LOW_LATENCY = 12, EXCLUSIVE = 0;

    private final FloatBuffer s;
    private final IntBuffer ints;
    private final Handle handle;
    @SuppressWarnings("unused")
    private final ByteBuffer keep;

    public GelSound() {
        Engine.require();
        ByteBuffer bytes = ByteBuffer.allocateDirect((IN + STATUS_N) * 4).order(ByteOrder.nativeOrder());
        s = bytes.asFloatBuffer();
        ints = bytes.asIntBuffer();
        keep = bytes;
        long h = J.nNew();
        handle = new Handle(h, Restart.SOUND, J::nFree);
        Cleanup.register(this, handle);
        if (!J.nBind(h, bytes)) throw new IllegalStateException("engine state buffer refused");
    }

    /** New global settings as JSON; false when it isn't JSON. Every item's own ({@link #look}) stays, over the new ones. */
    public boolean setup(String json) { return J.nSetup(handle.now(), json); }

    /** Item settings numbered {@code id} (0..), as JSON over the global ones; null drops them. */
    public void look(int id, String json) { J.nLook(handle.now(), id, json); }

    /** Where "Record sound" keeps what played (click-capture.wav), when the setup's capture is on; null nowhere. */
    public void captureDir(String dir) { J.nCaptureDir(handle.now(), dir); }

    /**
     * The next click's place: item {@code index} of {@code count} in its level ({@code index} -1: none),
     * what the item is ({@code key}, a stable hash; {@code hasKey} false: nothing), its own note
     * (semitones from the plain pitch; {@code hasNote} false: none), how hard its snap kicks the dot
     * (1 a plain snap), the finger's speed 0..1 and its place across the screen 0..1 (NaN not known).
     * The level's gel body stays the global one unless {@link #goo} says otherwise; items' ys none
     * unless {@link #ys} gives them.
     */
    public void at(int index, int count, int key, boolean hasKey, int note, boolean hasNote, float kick, float speed, float x) {
        s.put(INDEX, index); s.put(COUNT, count); ints.put(KEY, key); s.put(HAS_KEY, hasKey ? 1f : 0f);
        ints.put(NOTE, note); s.put(HAS_NOTE, hasNote ? 1f : 0f); s.put(KICK, kick); s.put(SPEED, speed); s.put(X, x);
        s.put(GOO, 0f); s.put(YS, 0f);
    }

    /** The click's level has a gel body of its own ({@code has}: ring Hz, settling ms, mode damping), or none. */
    public void goo(boolean has, float hz, float settleMs, float modeDamp) {
        s.put(GOO, has ? 2f : 1f); s.put(GOO_HZ, hz); s.put(GOO_SETTLE_MS, settleMs); s.put(GOO_DAMP, modeDamp);
    }

    /** The level's items' screen ys, for pitch that follows the screen: {@code n} of them (a level longer than {@link #MOST_YS} follows its items' order instead). */
    public void ys(float[] ys, int n) {
        int k = Math.min(n, MOST_YS);
        s.put(YS, k);
        for (int i = 0; i < k; i++) s.put(YS + 1 + i, ys[i]);
    }

    /** The app's moment {@code kind} ({@link #PICK}, {@link #OPEN}, {@link #RUN}) at the place last written, with item settings {@code look}. */
    public void click(int kind, int look) {
        if (FAST) C.nClick(handle.now(), kind, look); else J.nClick(handle.now(), kind, look);
    }

    /** The frame's signal {@code i} ({@code GelFeedback}'s order), before {@link #follow}. */
    public void signal(int i, float v) { s.put(SIGNALS + i, v); }

    /** The frame's signals as written, the frame {@code ageS} seconds old (any other number than 0 to 0.1: not known). */
    public void follow(float ageS) {
        if (FAST) C.nFollow(handle.now(), ageS); else J.nFollow(handle.now(), ageS);
    }

    /** One of the engine's events ({@code GelFeedback}'s kinds), due in {@code delayMs}; negative when that is past: one long past isn't heard, which the engine sees to. */
    public void event(int kind, float delayMs, float size, float way) {
        if (FAST) C.nEvent(handle.now(), kind, delayMs, size, way); else J.nEvent(handle.now(), kind, delayMs, size, way);
    }

    /** The goo is gone, or not heard any more: its sounds let go. */
    public void calm() {
        if (FAST) C.nCalm(handle.now()); else J.nCalm(handle.now());
    }

    /** The player behind, for {@link GelDot}'s sounds. */
    long handle() { return handle.now(); }

    /** The finger left its item or lifted: every held note lets go. */
    public void releaseHeld() {
        if (FAST) C.nReleaseHeld(handle.now()); else J.nReleaseHeld(handle.now());
    }

    /** A swipe starts: the stream is asked for now when the sound is on, so the first click isn't late. */
    public void wake() {
        if (FAST) C.nWake(handle.now()); else J.nWake(handle.now());
    }

    /** Where the mix plays: {@link #FULL_RANGE} or {@link #PHONE_SPEAKER} (the bass it can't play cut). {@link #follow(android.content.Context)} sees to it. */
    public void output(int output) {
        if (FAST) C.nOutput(handle.now(), output); else J.nOutput(handle.now(), output);
    }

    /** What plays the app's sounds now, kept up with as headphones come and go; one follower an app. */
    private static AudioDeviceCallback follower;

    /** From now on {@link #output} is what the phone plays the app's sounds on: its own speaker, or anything else (headphones, Bluetooth, a car). */
    public void follow(Context context) {
        AudioManager audio = context.getSystemService(AudioManager.class);
        if (audio == null) return;
        // As the engine opens its stream: routed like the system's touch sounds.
        AudioAttributes ours = new AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
            .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
            .build();
        AudioDeviceCallback next = new AudioDeviceCallback() {
            @Override
            public void onAudioDevicesAdded(AudioDeviceInfo[] added) { output(outputOf(audio, ours)); }
            @Override
            public void onAudioDevicesRemoved(AudioDeviceInfo[] removed) { output(outputOf(audio, ours)); }
        };
        output(outputOf(audio, ours));
        synchronized (GelSound.class) {
            if (follower != null) audio.unregisterAudioDeviceCallback(follower);
            follower = next;
            audio.registerAudioDeviceCallback(next, null);
        }
    }

    private static int outputOf(AudioManager audio, AudioAttributes ours) {
        for (AudioDeviceInfo first : audio.getAudioDevicesForAttributes(ours)) {
            int type = first.getType();
            boolean own = type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER || type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER_SAFE;
            return own ? PHONE_SPEAKER : FULL_RANGE;
        }
        return FULL_RANGE;
    }

    /** The stream's status now, then {@link #info} reads it. */
    public void status() {
        if (FAST) C.nStatus(handle.now()); else J.nStatus(handle.now());
    }

    /** A fact of the last {@link #status}: {@link #OPEN_NOW} (1 open) .. {@link #LATE_MS}. */
    public float info(int which) { return s.get(IN + which); }

    /** What {@code kind}'s click with item settings {@code look} sounds like, for the vibration: count, gap ms, fade, attack ms, decay ms, level. */
    public float[] pulses(int kind, int look) { return J.nPulses(handle.now(), kind, look); }

    /** The length of each step of {@link #vibration}, ms. */
    public static final int VIBRATION_STEP_MS = 5;

    /**
     * {@code kind}'s click with item settings {@code look}, felt: how strong the motor runs, 0 to 255,
     * in each {@link #VIBRATION_STEP_MS}; null when nothing of it is. {@code strength} 0 to 1;
     * {@code lengthMs}: the longest a pulse is; {@code repeats}: every one of them, else the first
     * alone. {@code taps}: how many of the bounce after it ({@link GelTaps#take} gives them and its
     * two arrays, which may be null for 0), {@code bounce} (0 to 1) as strong as the click.
     */
    public int[] vibration(int kind, int look, float strength, int lengthMs, boolean repeats, int taps, float[] tapMs, float[] tapLevel, float bounce) {
        return J.nVibration(handle.now(), kind, look, strength, lengthMs, repeats, taps, tapMs, tapLevel, bounce);
    }

    /**
     * The note item {@code index} of {@code count} gets from the scale or tune set, cents from the plain
     * pitch, the items listed down the screen ({@code down}) or up it; NaN when it has none of its own
     * (a tune that plays on from click to click).
     */
    public float note(int index, int count, boolean down) { return J.nNote(handle.now(), index, count, down); }

    /** {@code cents} from middle C as a note's name, and what it is off it: "E4", "C4 +40¢". */
    public static String noteName(float cents) { return J.nNoteName(cents); }

    /** The scales a click can follow: each one's id ("off" first), then its label. */
    public static String[] scales() { return J.nScales(false); }

    /** The tunes a click can play: each one's id, then its label; "off" isn't among them. */
    public static String[] tunes() { return J.nScales(true); }

    /**
     * The ready-made sounds, JSON: {"instruments": [{id, label, recipe}], "recipes": [{id, label, tone:
     * [partials, tilt, hollow, stretch, damping, noise], sharpness, ring, body, attack}], "sounds":
     * [...]}. An instrument's recipe is the one nearest it, for a sound set before it could be built;
     * "sounds" are entries of a setup's bank, each off.
     */
    public static String presets() { return J.nPresets(); }

    /** How far a goo sound's Pitch effect bends at full amount by a signal that shifts it, cents. */
    public static float shiftCents() { return J.nShiftCents(); }

    /** {@code kind}'s click with item settings {@code look}, alone, 16-bit mono at its level: the settings' graph. */
    public short[] wave(int kind, int look) { return J.nWave(handle.now(), kind, look); }

    /** {@code kind}'s click's pitch with item settings {@code look}, Hz. */
    public float pitch(int kind, int look) { return J.nPitch(handle.now(), kind, look); }

    /** {@code kind}'s click with item settings {@code look} as the settings play it: at its plain pitch, never held. */
    public void preview(int kind, int look) { J.nPreview(handle.now(), kind, look); }

    /**
     * Goo sound {@code json} (one of the bank's) struck once, as an event of {@code size} with a snap of
     * {@code kick} would; {@code source} its place among the sounds that play (-1 none); {@code held} holds it
     * a moment (let go with {@link #releaseHeld}). False when it isn't a sound.
     */
    public boolean audition(String json, int source, float size, float kick, boolean held) {
        return J.nAudition(handle.now(), json, source, size, kick, held);
    }

    @Override
    public void close() { handle.run(); }

    static final class C {
        private C() {}
        @CriticalNative static native void nClick(long h, int kind, int look);
        @CriticalNative static native void nFollow(long h, float ageS);
        @CriticalNative static native void nEvent(long h, int kind, float delayMs, float size, float way);
        @CriticalNative static native void nReleaseHeld(long h);
        @CriticalNative static native void nWake(long h);
        @CriticalNative static native void nCalm(long h);
        @CriticalNative static native void nOutput(long h, int output);
        @CriticalNative static native void nStatus(long h);
    }

    static final class J {
        private J() {}
        static native long nNew();
        static native void nFree(long h);
        @FastNative static native boolean nBind(long h, ByteBuffer io);
        static native boolean nSetup(long h, String json);
        static native void nLook(long h, int id, String json);
        static native void nCaptureDir(long h, String dir);
        static native float[] nPulses(long h, int kind, int look);
        static native short[] nWave(long h, int kind, int look);
        static native float nPitch(long h, int kind, int look);
        static native void nPreview(long h, int kind, int look);
        static native int[] nVibration(long h, int kind, int look, float strength, int lengthMs, boolean repeats, int taps, float[] tapMs, float[] tapLevel, float bounce);
        static native float nNote(long h, int index, int count, boolean down);
        static native String nNoteName(float cents);
        static native String[] nScales(boolean tunes);
        static native String nPresets();
        static native float nShiftCents();
        static native boolean nAudition(long h, String json, int source, float size, float kick, boolean held);
        static native void nClick(long h, int kind, int look);
        static native void nFollow(long h, float ageS);
        static native void nEvent(long h, int kind, float delayMs, float size, float way);
        static native void nReleaseHeld(long h);
        static native void nWake(long h);
        static native void nCalm(long h);
        static native void nOutput(long h, int output);
        static native void nStatus(long h);
    }
}
