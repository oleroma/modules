package oleroma.engine;

import java.lang.ref.Cleaner;

/** Frees native objects the app never closed, once they are unreachable. */
final class Cleanup {
    private Cleanup() {}

    private static final Cleaner CLEANER = Cleaner.create();

    static void register(Object owner, Runnable free) {
        CLEANER.register(owner, free);
    }
}
