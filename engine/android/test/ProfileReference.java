import java.util.HashMap;
import java.util.Map;
import oleroma.engine.Profile;

/** The engine's swipely profile reaches Java in swipely's own keys and units. */
public class ProfileReference {
    public static void main(String[] a) {
        Profile.use("swipely");
        check(Profile.get("goo_density_pct", -1) == 100, "density " + Profile.get("goo_density_pct", -1));
        check(Profile.get("goo_ink_diffusion_pct", -1) == 30, "ink diffusion");
        check(Profile.get("no_such_key", 7) == 7, "fallback");
        check(Profile.on("lamp", false), "lamp on");
        Profile.use("nobody");
        check(Profile.get("goo_density_pct", 5) == 5, "no profile");
        System.out.println("profile: swipely's own settings from the engine");
    }

    static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }
}
