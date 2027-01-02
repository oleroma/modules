package android.app;

import java.util.List;

/** A compile-time stand-in for Android's own (not in the jar). */
public class ActivityManager {
    public List<ApplicationExitInfo> getHistoricalProcessExitReasons(String name, int pid, int most) { return null; }
}
