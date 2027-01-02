package android.content.pm;

/** A compile-time stand-in for Android's own (not in the jar). */
public abstract class PackageManager {
    public static class NameNotFoundException extends Exception {}
    public abstract PackageInfo getPackageInfo(String name, int flags) throws NameNotFoundException;
}
