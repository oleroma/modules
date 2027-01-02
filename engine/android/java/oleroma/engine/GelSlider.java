package oleroma.engine;

/**
 * A setting's slider and the number beside it, the same in every app: for the engine's settings
 * ({@link GelChip#settings}' min, max, step, log and last) and the app's own.
 */
public final class GelSlider {
    private final float min, max, step;
    private final boolean log;
    private final String last;

    /**
     * From {@code min} to {@code max}, by {@code step} (0: smooth), over the value or ({@code log}) its
     * logarithm; {@code last}: what its last stop is called in place of the number, or null.
     */
    public GelSlider(float min, float max, float step, boolean log, String last) {
        Engine.require();
        this.min = min;
        this.max = max;
        this.step = step;
        this.log = log;
        this.last = last;
    }

    /** Its last stop: it goes from 0 to this. */
    public int stops() { return J.nStops(min, max, step, log); }

    /** The stop nearest value {@code v}. */
    public int stop(float v) { return J.nStop(min, max, step, log, v); }

    /** The value at stop {@code k}. */
    public float value(int k) { return J.nValue(min, max, step, log, k); }

    /** {@code v} as it is written beside it. */
    public String text(float v) { return J.nText(min, max, step, log, last, v); }

    static final class J {
        private J() {}
        static native int nStops(float min, float max, float step, boolean log);
        static native int nStop(float min, float max, float step, boolean log, float v);
        static native float nValue(float min, float max, float step, boolean log, int k);
        static native String nText(float min, float max, float step, boolean log, String last, float v);
    }
}
