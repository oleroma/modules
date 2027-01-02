import java.nio.ByteBuffer;
import oleroma.engine.Engine;
import oleroma.engine.GelFluid;
import oleroma.engine.GelMenu;

/**
 * A menu through the Java bridge: it gets ready with its liquid's graphics chip, takes pictures and
 * frames with no surface to show them on, and closes. (What it draws: engine/rust tests/menu.rs.)
 *   java -Djava.library.path=<dir of libengine_jni> -cp <classes> MenuReference
 */
public final class MenuReference {
    public static void main(String[] args) throws Exception {
        if (!Engine.available()) throw new IllegalStateException("library didn't load", Engine.failure());
        try (GelFluid liquid = new GelFluid(); GelMenu menu = GelMenu.of(liquid)) {
            check(menu != null, "a menu for the liquid");
            check(menu.start() == 0, "nothing to draw on yet");
            frame(menu);
            liquid.chip();
            for (int k = 0; k < 600 && menu.start() == 0 && !menu.status().contains("failed"); k++) Thread.sleep(100);
            if (menu.start() == 0 && menu.status().contains("failed: adapter")) {
                // A computer without a graphics chip, such as the one that builds a release.
                frame(menu);
                menu.detach();
                System.out.println("menu: says why it can't draw here (" + menu.status() + ")");
                return;
            }
            check(menu.start() == 1, "ready with the liquid's graphics chip, with no step taken");
            menu.outline(new float[] {1f, 0f, 0f, 1f, -1f, 0f, 0f, -1f});
            check(menu.picture(1, 2, 2, ByteBuffer.allocateDirect(16)), "a picture taken");
            check(!menu.picture(2, 2, 2, ByteBuffer.allocateDirect(15)), "a buffer too small refused");
            for (int k = 0; k < 3; k++) frame(menu);
            String status = "";
            for (int k = 0; k < 600 && !(status = menu.status()).contains("1 pictures"); k++) Thread.sleep(50);
            check(status.contains("1 pictures") && status.contains("no surface"), status);
            // More than a list takes: what doesn't fit is left out.
            menu.begin();
            float[] shapes = new float[GelMenu.SHAPES_MAX * GelMenu.SHAPE_N];
            for (int k = 0; k < 100; k++) menu.pass(1f, 0f, 0f, 0f, false, null, 0f, 0f, null, null, shapes, GelMenu.SHAPES_MAX);
            menu.show();
            menu.detach();
            menu.forget(1);
            try (GelMenu second = GelMenu.of(liquid)) {
                check(second.start() == menu.start(), "a second menu of the liquid's, ready with the first");
                frame(second);
            }
        }
        System.out.println("menu: gets ready, takes pictures and frames, and closes");
    }

    static void frame(GelMenu menu) {
        menu.begin();
        menu.shadow(GelMenu.BOX, 52f, 54f, 40f, 40f, 10f, 0f, 0f, 0f, 8f, 0x40000000);
        menu.shape(GelMenu.BOX, 50f, 50f, 40f, 40f, 10f, 0f, 0f, 0f, 0f, 0xFF202020);
        menu.line(0f, 0f, 9f, 9f, 2f, -1, 0);
        menu.glow(GelMenu.CIRCLE, 50f, 50f, 20f, -1, 0f, 0f, null);
        menu.inner(GelMenu.ICON, 50f, 50f, 20f, -1, .1f, 1f, 1f, 0f, 0f, 0f, 0f, 0f, true);
        menu.group(0f, 0f, 100f, 100f, .5f, 0);
        menu.picture(1, 40f, 40f, 60f, 60f, 1f);
        menu.stencil(1, 40f, 40f, 60f, 60f, 0xFFFF0000);
        menu.end();
        float[] dot = new float[GelMenu.SHAPE_N];
        dot[0] = dot[1] = 50f;
        dot[2] = dot[9] = 20f;
        dot[10] = 2f;
        menu.pass(10f, 0f, 0f, 1f, false, new float[] {50f, 50f, 20f}, Float.NaN, Float.NaN, new float[] {50f, 50f, 20f}, new float[4], dot, 1);
        menu.goo(GelMenu.ALL, false);
        menu.melt(10f, 4f, 1f, 1f, false, Float.NaN, Float.NaN);
        menu.level(.5f, 0x80000000);
        menu.rectangle(0xFF202020, 5f, 5f, 95f, 30f, 8f);
        menu.swell(50f, 50f, 1.5f, 40f, 4f);
        menu.strip(0xFF202020, 20f, 50f, 80f, 50f, 15f, 0f, -6f);
        menu.band(0xFF202020, 50f, 50f, 40f, 8f, 0f, 3f, true, 2f);
        menu.still();
        menu.background(0xFF303030, GelMenu.ICON, 30f, 50f, 10f, true);
        menu.dot(GelMenu.CIRCLE, 50f, 50f, 20f, .1f, 0f, new float[] {.1f, 0f, 0f, 0f}, new float[] {30f, 50f, 12f}, 90f, 50f, .5f, 2f);
        menu.goo(GelMenu.ALL, false);
        menu.glowOnDot(GelMenu.ICON, 50f, 50f, 18f, 0x80FFFFFF);
        menu.onGoo(1, 40f, 40f, 60f, 60f);
        menu.show();
    }

    static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }
}
