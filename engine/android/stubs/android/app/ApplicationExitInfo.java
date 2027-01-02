package android.app;

/** A compile-time stand-in for Android's own (not in the jar). */
public class ApplicationExitInfo {
    public static final int REASON_SIGNALED = 2, REASON_CRASH = 4, REASON_CRASH_NATIVE = 5, REASON_ANR = 6, REASON_INITIALIZATION_FAILURE = 7;
    public int getReason() { return 0; }
    public int getStatus() { return 0; }
    public long getTimestamp() { return 0; }
}
