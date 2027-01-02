package android.content;

/** A compile-time stand-in for Android's own (not in the jar). */
public abstract class Context {
    public abstract <T> T getSystemService(Class<T> service);
    public abstract ContentResolver getContentResolver();
    public abstract android.content.pm.PackageManager getPackageManager();
    public abstract android.content.pm.ApplicationInfo getApplicationInfo();
    public abstract String getPackageName();
    public abstract java.io.File getFilesDir();
}
