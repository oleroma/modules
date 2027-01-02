import oleroma.engine.GelChip;
import oleroma.engine.GelColour;
import oleroma.engine.GelSlider;
import oleroma.engine.GelSound;

/** How the engine's settings are shown, and its ready-made sounds, reach Java. */
public final class RowsReference {
    public static void main(String[] a) {
        GelSlider tenths = new GelSlider(0f, 2f, 0.1f, false, "Always");
        check(tenths.stops() == 20 && tenths.stop(0.52f) == 5 && tenths.value(5) == 0.5f, "stops");
        check(tenths.text(0.5f).equals("0.5") && tenths.text(2f).equals("Always"), tenths.text(2f));
        check(new GelSlider(1f, 100f, 0f, true, null).text(100f).equals("100"), "no name for the last stop");

        String settings = GelChip.settings("swipely");
        check(settings.contains("\"colour\":\"film\""), "which settings are one colour");
        float[] own = GelChip.appValues("swipely", new String[0], new float[0]);
        float[] vals = own.clone();
        check("Film colour".equals(GelColour.label("film")) && GelColour.label("none") == null, "the row's label");
        check(GelColour.set("film", vals, own, 0xFF00FF00) && GelColour.of("film", vals) == 0xFF00FF00, "set to green");
        check(GelColour.set("film", vals, own, GelColour.of("film", own)) && java.util.Arrays.equals(vals, own), "its own again");
        check(!GelColour.set("none", vals, own, 0) && !GelColour.set("film", new float[2], own, 0), "not those");

        check(GelSound.presets().startsWith("{\"instruments\":["), "the presets");
        System.out.println("rows: sliders, colours and sounds reach Java");
    }

    static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }
}
