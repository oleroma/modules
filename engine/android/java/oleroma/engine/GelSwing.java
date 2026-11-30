package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;

/**
 * What a ringing spring will do, worked out from where it is (engine/rust {@code taps::SwingAhead},
 * a port of swipely's {@code SwingAhead}): {@code x} its place, {@code v} its speed, {@code wd} its
 * ring (radians a second), {@code sigma} its decay (a second). Plain maths, no state.
 */
public final class GelSwing {
    private GelSwing() {}

    private static final boolean FAST = Engine.fastCalls();

    /** Seconds until it next passes through zero. */
    public static float zeroIn(float x, float v, float wd, float sigma) {
        return FAST ? C.nZeroIn(x, v, wd, sigma) : J.nZeroIn(x, v, wd, sigma);
    }

    /** Seconds until its next peak on the side above zero. */
    public static float peakIn(float x, float v, float wd, float sigma) {
        return FAST ? C.nPeakIn(x, v, wd, sigma) : J.nPeakIn(x, v, wd, sigma);
    }

    /** How far it still swings {@code t} seconds on: its envelope. */
    public static float swingAt(float x, float v, float wd, float sigma, float t) {
        return FAST ? C.nSwingAt(x, v, wd, sigma, t) : J.nSwingAt(x, v, wd, sigma, t);
    }

    /** Where it is {@code t} seconds on. */
    public static float placeAt(float x, float v, float wd, float sigma, float t) {
        return FAST ? C.nPlaceAt(x, v, wd, sigma, t) : J.nPlaceAt(x, v, wd, sigma, t);
    }

    static final class C {
        private C() {}
        @CriticalNative static native float nZeroIn(float x, float v, float wd, float sigma);
        @CriticalNative static native float nPeakIn(float x, float v, float wd, float sigma);
        @CriticalNative static native float nSwingAt(float x, float v, float wd, float sigma, float t);
        @CriticalNative static native float nPlaceAt(float x, float v, float wd, float sigma, float t);
    }

    static final class J {
        private J() {}
        static native float nZeroIn(float x, float v, float wd, float sigma);
        static native float nPeakIn(float x, float v, float wd, float sigma);
        static native float nSwingAt(float x, float v, float wd, float sigma, float t);
        static native float nPlaceAt(float x, float v, float wd, float sigma, float t);
    }
}
