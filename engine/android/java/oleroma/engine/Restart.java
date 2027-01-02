package oleroma.engine;

/**
 * The engine started afresh while the app runs ({@link Engine#restart}): each of the engine's objects
 * starts afresh as it is next called, on the thread that calls it.
 */
final class Restart {
    private Restart() {}

    /** What an object is (engine/android {@code restart.rs}). */
    static final int NOTHING = 0, BODY = 1, TRAIL = 2, TAPS = 3, FEEDBACK = 4, DRIVE = 5, SLOSH = 6, FRAME = 7,
        GOVERNOR = 8, FLUID = 9, CHIP = 10, SOUND = 11, DOT = 12;

    private static volatile int starts;

    /** How many times the engine was started afresh. */
    static int starts() {
        return starts;
    }

    /** Every object from now on; false when the engine can't. */
    static synchronized boolean all() {
        if (!Engine.available()) return false;
        try {
            J.nRestart(NOTHING, 0);
        } catch (UnsatisfiedLinkError old) {
            return false;
        }
        starts++;
        return true;
    }

    /** The object of {@code kind} behind handle {@code h}, now. */
    static void object(int kind, long h) {
        J.nRestart(kind, h);
    }

    static final class J {
        private J() {}
        static native void nRestart(int kind, long h);
    }
}
