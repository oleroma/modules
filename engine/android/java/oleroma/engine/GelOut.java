package oleroma.engine;

/**
 * A {@link GelMixer} played through Android's real-time audio stream (AAudio): the phone's audio
 * thread mixes each block exactly when the speaker needs it, behind a fixed buffer of one mixed
 * block and two of the phone's bursts. The app keeps feeding the mixer from its own thread ({@link GelMixer#start},
 * {@link GelMixer#follow}, ...) but never calls {@link GelMixer#render} while a stream plays it.
 * Close the stream before the mixer.
 */
public final class GelOut implements AutoCloseable {
    /** {@link #info} kinds. */
    public static final int PERFORMANCE_MODE = 0, SHARING_MODE = 1, BURST = 2, BUFFER = 3, CAPACITY = 4, RAN_DRY = 5, BLOCK_COST_US = 6;
    /** AAudio's low-latency performance mode and exclusive sharing mode, as {@link #info} gives them. */
    public static final int LOW_LATENCY = 12, EXCLUSIVE = 0;

    private final Handle handle;
    @SuppressWarnings("unused")
    private final GelMixer mixer;

    private GelOut(long h, GelMixer mixer) {
        handle = new Handle(h, J::nFree);
        this.mixer = mixer;
        Cleanup.register(this, handle);
    }

    /**
     * Opens and starts a stream playing {@code mixer}, keeping the last seconds it plays when
     * {@code capture}; null when the phone gives none.
     */
    public static GelOut open(GelMixer mixer, boolean capture) {
        Engine.require();
        long h = J.nOpen(mixer.handle(), capture);
        return h == 0 ? null : new GelOut(h, mixer);
    }

    /** Anything sounded in the last block. */
    public boolean busy() { return (J.nState(handle.h) & 1) != 0; }

    /** The stream died (its device went away, the audio server restarted): open a new one. */
    public boolean dead() { return (J.nState(handle.h) & 2) != 0; }

    /** How late the last struck note reaches the speaker, ms; negative when not known. */
    public float latencyMs() { return J.nLatency(handle.h); }

    /** One of the stream's numbers ({@link #PERFORMANCE_MODE} ... {@link #BLOCK_COST_US}). */
    public int info(int kind) { return J.nInfo(handle.h, kind); }

    /** The last seconds played, stereo interleaved, oldest first (empty unless opened to capture). */
    public float[] capture() {
        float[] c = J.nCapture(handle.h);
        return c == null ? new float[0] : c;
    }

    /** Stops and closes the stream. */
    @Override
    public void close() { handle.run(); }

    static final class J {
        private J() {}
        static native long nOpen(long mixer, boolean capture);
        static native void nFree(long h);
        static native int nState(long h);
        static native float nLatency(long h);
        static native int nInfo(long h, int kind);
        static native float[] nCapture(long h);
    }
}
