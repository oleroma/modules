package oleroma.engine;

import android.content.ContentResolver;
import android.content.Context;
import android.hardware.display.DisplayManager;
import android.os.PowerManager;
import android.provider.Settings;
import android.view.Display;

/**
 * What the phone says about its power and its screen, for {@link GelDot#power}: {@link #read} it as a
 * swipe starts.
 */
public final class Device {
    /** The system's power mode: {@link GelDot#BATTERY}, {@link GelDot#NORMAL} or {@link GelDot#PERFORMANCE}. */
    public final int mode;
    /** The screen's refresh rate, Hz. */
    public final int screenHz;

    private Device(int mode, int screenHz) {
        this.mode = mode;
        this.screenHz = screenHz;
    }

    private static final int SLOWEST_HZ = 24, USUAL_HZ = 60;

    /** As it is now. */
    public static Device read(Context context) {
        PowerManager power = context.getSystemService(PowerManager.class);
        DisplayManager displays = context.getSystemService(DisplayManager.class);
        Display screen = displays == null ? null : displays.getDisplay(Display.DEFAULT_DISPLAY);
        float hz = screen == null ? USUAL_HZ : screen.getRefreshRate();
        ContentResolver from = context.getContentResolver();
        // (OnePlus and Oppo have a stronger saver and a performance mode of their own.)
        boolean saver = (power != null && power.isPowerSaveMode()) || makers(from, "super_powersave_mode_state");
        return new Device(modeOf(saver, makers(from, "high_performance_mode_on")), Math.max(SLOWEST_HZ, Math.round(hz)));
    }

    /** A saver beats a performance mode left on. */
    static int modeOf(boolean saver, boolean performance) {
        return saver ? GelDot.BATTERY : performance ? GelDot.PERFORMANCE : GelDot.NORMAL;
    }

    /** Whether the phone maker's own setting {@code key} is on; a phone may have none, or not let an app read it. */
    private static boolean makers(ContentResolver from, String key) {
        try {
            return Settings.System.getInt(from, key, -1) == 1;
        } catch (RuntimeException e) {
            return false;
        }
    }
}
