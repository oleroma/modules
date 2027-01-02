package oleroma.engine;

import java.util.function.LongConsumer;

/**
 * A native object's handle, freed once, whether by {@code close()} or by the garbage collector
 * ({@link Cleanup}). Zero once freed: the engine ignores a zero handle, so a call after close does
 * nothing.
 */
final class Handle implements Runnable {
    private volatile long h;
    private final LongConsumer free;
    /** What the object is, for the engine to start it afresh ({@link Restart}). */
    private final int kind;
    /** The engine's start the object is from. */
    private volatile int start = Restart.starts();
    /** Freed first, with this one (a trail's body view). */
    private volatile Handle with;

    Handle(long h, int kind, LongConsumer free) {
        this.h = h;
        this.kind = kind;
        this.free = free;
    }

    void freeWith(Handle other) {
        with = other;
    }

    /** Whether another handle is freed with this one, and isn't yet. */
    boolean holds() {
        Handle w = with;
        return w != null && w.h != 0;
    }

    /** The handle, for a call: the object is started afresh first when the engine was since the last. */
    long now() {
        if (start != Restart.starts()) follow();
        return h;
    }

    private synchronized void follow() {
        int now = Restart.starts();
        if (start == now) return;
        if (h != 0) Restart.object(kind, h);
        start = now;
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
