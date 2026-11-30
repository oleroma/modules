package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;

/**
 * How the engine's natives are called. Each class has its natives twice: {@code C}, marked
 * {@code @CriticalNative} (a plain C call on ART, a few tens of ns), and {@code J}, plain natives,
 * for a VM that doesn't honour the mark (a desktop JVM, or an app build that dropped it). The library
 * binds both when it loads; {@link #fast()} says once which one works, and every call takes that one.
 */
final class Calls {
    private Calls() {}

    private static final long PROBE = 0x5EA1_0F_E9_1DE5_0B5EL;

    /** Whether the critical copies work here. Call only once the library is loaded. */
    static boolean fast() {
        try {
            return C.nProbe(PROBE) == PROBE;
        } catch (Throwable t) {
            return false;
        }
    }

    static final class C {
        private C() {}
        @CriticalNative static native long nProbe(long x);
    }

    static final class J {
        private J() {}
        static native long nProbe(long x);
    }
}
