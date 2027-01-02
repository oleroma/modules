package android.provider;

/** A compile-time stand-in for Android's own (not in the jar). */
public final class Settings {
    public static final class System {
        public static int getInt(android.content.ContentResolver from, String name, int otherwise) { return otherwise; }
    }
}
