package oleroma.engine;

import java.util.function.LongConsumer;

/**
 * A native object's handle, freed once, whether by {@code close()} or by the garbage collector
 * ({@link Cleanup}). Zero once freed: the engine ignores a zero handle, so a call after close does
 * nothing.
 */
final class Handle implements Runnable {
    volatile long h;
    private final LongConsumer free;
    /** Freed first, with this one (a trail's body view). */
    private volatile Handle with;

    Handle(long h, LongConsumer free) {
        this.h = h;
        this.free = free;
    }

    void freeWith(Handle other) {
        with = other;
    }

    @Override
    public synchronized void run() {
        Handle w = with;
        if (w != null) w.run();
        long x = h;
        h = 0;
        if (x != 0) free.accept(x);
    }
}
