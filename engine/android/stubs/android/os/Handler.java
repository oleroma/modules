package android.os;

/** A compile-time stand-in for Android's own (not in the jar). */
public class Handler {
    public Handler(Looper looper) {}
    public final boolean postDelayed(Runnable what, long ms) { return false; }
}
