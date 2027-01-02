package android.content.pm;

/** A compile-time stand-in for Android's own (not in the jar). */
public class ApplicationInfo extends PackageItemInfo {
    @Override
    public CharSequence loadLabel(PackageManager from) { return null; }
}
