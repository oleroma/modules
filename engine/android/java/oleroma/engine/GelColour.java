package oleroma.engine;

/**
 * Settings that are one colour together (hue, vividness, brightness, opacity), which an app shows as
 * one row: {@link GelChip#settings} names the colour each such setting is part of.
 */
public final class GelColour {
    private GelColour() {}

    /** The row's label, such as "Film colour"; null when no colour is called {@code name}. */
    public static String label(String name) {
        Engine.require();
        return J.nLabel(name);
    }

    /** The colour {@code name} with every setting's value {@code vals}, ARGB. */
    public static int of(String name, float[] vals) {
        Engine.require();
        return J.nOf(name, vals);
    }

    /**
     * Sets its settings in {@code vals} to {@code argb}. {@code own}: the app's defaults, whose colour is
     * set back to the digit. A grey keeps the hue there is. False: no such colour, or not the settings.
     */
    public static boolean set(String name, float[] vals, float[] own, int argb) {
        Engine.require();
        return J.nSet(name, vals, own, argb);
    }

    static final class J {
        private J() {}
        static native String nLabel(String name);
        static native int nOf(String name, float[] vals);
        static native boolean nSet(String name, float[] vals, float[] own, int argb);
    }
}
