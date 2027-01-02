package android.media;

/** A compile-time stand-in for Android's own (not in the jar). */
public final class AudioAttributes {
    public static final int USAGE_ASSISTANCE_SONIFICATION = 13, CONTENT_TYPE_SONIFICATION = 4;
    public static class Builder {
        public Builder setUsage(int usage) { return this; }
        public Builder setContentType(int type) { return this; }
        public AudioAttributes build() { return null; }
    }
}
