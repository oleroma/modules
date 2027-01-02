package oleroma.engine;

import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;

/**
 * An app's whole menu drawn by the engine on the app's surface: panels and fans, their goo and its
 * look with a {@link GelFluid}'s liquid in the dot, backplates and shadows, icon backgrounds, icons,
 * letters and labels, some levels dimmed. The app works out where everything is and says it each
 * frame, back to front: {@link #begin}, then what shows, then {@link #show}. Icons, letters and labels are
 * pictures the app makes once ({@link #picture}).
 *
 * <p>The menu has a thread of its own, which draws and waits for the screen: no call here does. Until
 * {@link #start} gives a number the graphics chip isn't ready and nothing shows; whenever the number is
 * another than before, the chip is a new one and wants every picture again.
 *
 * <p>All places and sizes are px on the surface, colours ARGB. One thread at a time (the app's main thread).
 */
public final class GelMenu implements AutoCloseable {
    /** Shapes of {@link #shape}, {@link #shadow}, {@link #glow} and {@link #inner}. */
    public static final int CIRCLE = 0, BOX = 1, SQUIRCLE = 2, ARC = 3, ICON = 9;
    /** What of a pass draws ({@link #goo}): all of it, its panels, its dot, or only the dot's inner glow. */
    public static final int ALL = 0, PANELS = 1, DOT = 2, GLOW = 3;
    /** The most shapes a pass takes, and the numbers of each. */
    public static final int SHAPES_MAX = 64, SHAPE_N = 20;
    /** The most words a frame's list takes; what comes after them isn't drawn. */
    private static final int WORDS = 1 << 15;

    // The list's entries (engine/rust menu::list).
    private static final int SHAPE = 1, SHADOW = 2, LINE = 3, GLOWS = 4, INNER = 5, PICTURE = 6, GROUP = 7, END = 8, PASS = 9, GOO = 10,
        MELT = 11, LEVEL = 12, RECTANGLE = 13, BAND = 14, STRIP = 15, BACKGROUND = 16, DOTS = 17, GLOW_ON_DOT = 18, ON_GOO = 19;

    /** The finger the next shapes swell at ({@link #swell}). */
    private float swellX, swellY, swellMost = 1f, swellReach, swellWiden;

    private final FloatBuffer floats;
    private final IntBuffer ints;
    private final Handle handle;
    @SuppressWarnings("unused")
    private final ByteBuffer keep;
    /** The liquid, kept while its menu is. */
    @SuppressWarnings("unused")
    private final GelFluid liquid;
    /** The list's words so far, and whether one entry didn't fit. */
    private int n;
    private boolean over;

    private GelMenu(GelFluid liquid, long h) {
        this.liquid = liquid;
        ByteBuffer bytes = ByteBuffer.allocateDirect(4 * WORDS).order(ByteOrder.nativeOrder());
        floats = bytes.asFloatBuffer();
        ints = bytes.asIntBuffer();
        keep = bytes;
        // (Started afresh with its liquid, whose graphics chip it draws on.)
        handle = new Handle(h, Restart.NOTHING, J::nFree);
        Cleanup.register(this, handle);
        if (!J.nBind(h, bytes)) throw new IllegalStateException("engine menu buffer refused");
    }

    /**
     * A menu with {@code liquid} in its dot, on the graphics chip that runs it ({@link GelFluid#chip},
     * asked for by the app); null when the engine isn't loaded. A liquid may have several, each with
     * a surface of its own (a swipe's and the settings' preview): they share their pictures and the
     * icons' mask, given to either.
     */
    public static GelMenu of(GelFluid liquid) {
        if (!Engine.available()) return null;
        long h = J.nNew(liquid.handle());
        return h == 0 ? null : new GelMenu(liquid, h);
    }

    /**
     * Draws on {@code surface}, {@code w} by {@code h} px and see-through, from now on (a size that
     * changed: again): "", or why it can't.
     */
    public String attach(android.view.Surface surface, int w, int h) { return J.nAttach(handle.now(), surface, w, h); }

    /** The surface is going away: the engine is off it once this returns. */
    public void detach() { J.nDetach(handle.now()); }

    /** Which start of the graphics chip the menu is on, 0 while there is none. */
    public int start() { return J.nStart(handle.now()); }

    /**
     * The icons' mask ({@link #ICON}): the x and y of each corner of its outline, in radii round its
     * middle. An icon-shaped dot's liquid is walled in by it too, unless the app gave
     * {@link GelFluid#region} cells of its own.
     */
    public void outline(float[] xy) { J.nOutline(handle.now(), xy); }

    /**
     * Picture {@code id} from now on: {@code w} by {@code h} px in {@code pixels}, a direct buffer of
     * premultiplied RGBA from the top ({@code Bitmap.copyPixelsToBuffer} of an ARGB_8888 one). False
     * when the buffer isn't that big.
     */
    public boolean picture(int id, int w, int h, ByteBuffer pixels) { return J.nPicture(handle.now(), id, w, h, pixels); }

    /** Picture {@code id} isn't needed any more. */
    public void forget(int id) { J.nForget(handle.now(), id); }

    /** A new frame: nothing on it yet. */
    public void begin() {
        n = 0;
        over = false;
        still();
    }

    /** The frame as it was said since {@link #begin}, on the screen as soon as it takes it; an empty one clears it. */
    public void show() { J.nDraw(handle.now(), n); }

    /**
     * A shape of {@code type} round ({@code x}, {@code y}), filled, or its outline {@code width} px wide
     * along its edge. {@code a}: its radius (a box: half its width, {@code b} half its height, {@code c}
     * its corners' radius). An arc is a band with round ends: {@code a} its middle line's radius,
     * {@code b} half its thickness, and {@code c} to {@code f}: the cosine and sine of the turn that
     * brings its middle upright (a quarter turn less its middle's angle), then the sine and cosine of
     * half its sweep.
     */
    public void shape(int type, float x, float y, float a, float b, float c, float d, float e, float f, float width, int color) {
        outline(SHAPE, type, x, y, a, b, c, d, e, f, width, color);
    }

    /** {@link #shape}'s shadow alone, blurred as {@code Paint.setShadowLayer(blur)} does; a box's, circle's or arc's. Move x and y by how far it falls. */
    public void shadow(int type, float x, float y, float a, float b, float c, float d, float e, float f, float blur, int color) {
        outline(SHADOW, type, x, y, a, b, c, d, e, f, sigma(blur), color);
    }

    /** Skia's blur for a shadow layer's radius. */
    private static float sigma(float blur) { return 0.57735f * blur + 0.5f; }

    private void outline(int entry, int type, float x, float y, float a, float b, float c, float d, float e, float f, float w, int color) {
        if (full(12)) return;
        put(entry);
        put((float) type); put(x); put(y); put(a); put(b); put(c); put(d); put(e); put(f); put(w);
        put(color);
    }

    /** A line with round ends, {@code width} px wide, its colour going from {@code from} to {@code to}. */
    public void line(float x0, float y0, float x1, float y1, float width, int from, int to) {
        if (full(8)) return;
        put(LINE);
        put(x0); put(y0); put(x1); put(y1); put(width);
        put(from); put(to);
    }

    /**
     * A soft accent, {@code r} round: solid inside, fading out past its edge; squashed along
     * {@code angle} and lobed as the goo dot on it ({@code rim}: 4 numbers, or null).
     */
    public void glow(int type, float x, float y, float r, int color, float squash, float angle, float[] rim) {
        if (full(12)) return;
        put(GLOWS);
        put((float) type); put(x); put(y); put(r);
        put(color);
        put(squash); put(angle);
        for (int k = 0; k < 4; k++) put(rim == null ? 0f : rim[k]);
    }

    /**
     * An inner glow: the shape's skin, {@code thickness} radii thick, glowing in {@code color}.
     * {@code dim}: how much the finger at ({@code fx}, {@code fy}) dims its side (0: no finger);
     * {@code add}: light only added.
     */
    public void inner(int type, float x, float y, float r, int color, float thickness, float strength, float focus, float clarity, float bloom, float dim, float fx, float fy, boolean add) {
        if (full(15)) return;
        put(INNER);
        put((float) type); put(x); put(y); put(r);
        put(color);
        put(thickness); put(strength); put(focus); put(clarity); put(bloom); put(dim); put(fx); put(fy); put(add ? 1f : 0f);
    }

    /** Picture {@code id} in that rectangle, {@code alpha} (0 to 1) of it. */
    public void picture(int id, float left, float top, float right, float bottom, float alpha) {
        int a = Math.round(255f * Math.min(Math.max(alpha, 0f), 1f));
        picture(id, left, top, right, bottom, a << 24, false);
    }

    /** Picture {@code id} as a stencil, filled with {@code color}. */
    public void stencil(int id, float left, float top, float right, float bottom, int color) {
        picture(id, left, top, right, bottom, color, true);
    }

    private void picture(int id, float left, float top, float right, float bottom, int color, boolean stencil) {
        if (full(8)) return;
        put(PICTURE);
        put(id);
        put(left); put(top); put(right); put(bottom);
        put(color);
        put(stencil ? 1f : 0f);
    }

    /**
     * What follows, up to {@link #end}, is one picture inside that rectangle, {@code alpha} of it and
     * tinted with {@code tint}. No goo and no other group in it.
     */
    public void group(float left, float top, float right, float bottom, float alpha, int tint) {
        if (full(7)) return;
        put(GROUP);
        put(left); put(top); put(right); put(bottom); put(alpha);
        put(tint);
    }

    public void end() {
        if (full(1)) return;
        put(END);
    }

    /**
     * A pass of goo shapes said by name: those after it, up to the next pass, melt together over
     * {@code merge} px, the dot into the panels over {@code blend} (0 not), edges {@code edgeSoft}
     * (panels) and {@code dotSoft} (the rest) px soft; {@code glowOver}: the dot's inner glow is left
     * for a {@link #GLOW}. ({@code fx}, {@code fy}): the finger, NaN when up. At most
     * {@link #SHAPES_MAX} shapes a pass; each call below is one, a dot two or three.
     */
    public void melt(float merge, float blend, float edgeSoft, float dotSoft, boolean glowOver, float fx, float fy) {
        if (full(9)) return;
        put(MELT);
        put(merge); put(blend); put(edgeSoft); put(dotSoft); put(glowOver ? 1f : 0f);
        finger(fx, fy);
    }

    private void finger(float x, float y) {
        boolean down = !Float.isNaN(x) && !Float.isNaN(y);
        put(down ? 1f : 0f); put(down ? x : 0f); put(down ? y : 0f);
    }

    /** The pass's shapes after this are {@code opacity} (0 to 1) of themselves, those of a dimmed level tinted with {@code tint}. */
    public void level(float opacity, int tint) {
        if (full(3)) return;
        put(LEVEL);
        put(opacity);
        put(tint);
    }

    /**
     * The bands and strips after this swell as their items do near the finger at ({@code x},
     * {@code y}) (NaN: none): {@code most} times as big right there, fading out {@code reach} px off,
     * wider each way by {@code widen} px per unit of growth. Up to the next swell or {@link #still}.
     */
    public void swell(float x, float y, float most, float reach, float widen) {
        swellX = x; swellY = y; swellMost = most; swellReach = reach; swellWiden = widen;
    }

    /** The bands and strips after this don't swell. */
    public void still() { swell(Float.NaN, Float.NaN, 1f, 0f, 0f); }

    private void swell() {
        finger(swellX, swellY);
        put(swellMost); put(swellReach); put(swellWiden);
    }

    /** A panel: that rectangle, its corners {@code corner} px round. */
    public void rectangle(int color, float left, float top, float right, float bottom, float corner) {
        if (full(7)) return;
        put(RECTANGLE);
        put(color);
        put(left); put(top); put(right); put(bottom); put(corner);
    }

    /**
     * A fan's band round ({@code x}, {@code y}): {@code radius} px out, {@code half} px thick each
     * way, from one angle to the other (radians, 0 to the right, clockwise); a whole turn is a ring.
     * {@code round}: its ends are round, past the angles; else flat, at them. {@code out}: how far out
     * a point moves per unit of growth ({@link #swell}).
     */
    public void band(int color, float x, float y, float radius, float half, float from, float to, boolean round, float out) {
        if (full(10 + 6)) return;
        put(BAND);
        put(color);
        put(x); put(y); put(radius); put(half); put(from); put(to); put(round ? 1f : 0f);
        swell();
        put(out);
    }

    /**
     * A straight panel's strip with round ends, {@code half} px thick each way, from one end circle's
     * middle to the other's. ({@code outX}, {@code outY}): how far a point moves per unit of growth
     * ({@link #swell}); only across the strip.
     */
    public void strip(int color, float x0, float y0, float x1, float y1, float half, float outX, float outY) {
        if (full(9 + 6)) return;
        put(STRIP);
        put(color);
        put(x0); put(y0); put(x1); put(y1); put(half);
        swell();
        put(outX); put(outY);
    }

    /** An icon's background, of {@link #shape}'s {@code type}, {@code r} round; {@code seated}: on its panel, which it doesn't swell. */
    public void background(int color, int type, float x, float y, float r, boolean seated) {
        if (full(7)) return;
        put(BACKGROUND);
        put(color);
        put((float) type); put(x); put(y); put(r); put(seated ? 1f : 0f);
    }

    /**
     * The goo dot, with the liquid in it: coloured and glowing as the settings say. Its head (x, y,
     * r), its squash along {@code angle} and its rim's lobes round its path (4; null: none), its tail
     * (x, y, r; null: none). ({@code pullX}, {@code pullY}): the finger that pulls a drop out of it
     * (NaN: none), {@code share} (0 to 1) of the way there, at most {@code limit} radii (0: any).
     */
    public void dot(int type, float x, float y, float r, float squash, float angle, float[] rim, float[] tail, float pullX, float pullY, float share, float limit) {
        if (full(19)) return;
        put(DOTS);
        put((float) type); put(x); put(y); put(r); put(squash); put(angle);
        for (int q = 0; q < 4; q++) put(rim == null ? 0f : rim[q]);
        for (int q = 0; q < 3; q++) put(tail == null ? 0f : tail[q]);
        finger(pullX, pullY);
        put(share); put(limit);
    }

    /** The goo dot where {@code trail} has it ({@link GelTrail#place}), the finger pulling at it as above. */
    public void dot(int type, GelTrail trail, float pullX, float pullY, float share, float limit) {
        if (full(19)) return;
        put(DOTS);
        put((float) type); put(trail.getX()); put(trail.getY()); put(trail.getR()); put(trail.bent(0)); put(trail.getAngle());
        for (int q = 1; q <= 4; q++) put(trail.bent(q));
        put(trail.getTailX()); put(trail.getTailY()); put(trail.getTailR());
        finger(pullX, pullY);
        put(share); put(limit);
    }

    /** A {@link #glow} behind an icon, that bends with the frame's {@link #dot} as it passes, wherever in the order that is. */
    public void glowOnDot(int type, float x, float y, float r, int color) {
        if (full(6)) return;
        put(GLOW_ON_DOT);
        put((float) type); put(x); put(y); put(r);
        put(color);
    }

    /**
     * Picture {@code id} lies on the goo in that rectangle: the liquid is shallow under what it shows,
     * as the settings say. It draws nothing itself. Say every one; the engine takes those the dot
     * touches. The app's own {@link GelFluid} icons, when it gives any, go before these.
     */
    public void onGoo(int id, float left, float top, float right, float bottom) {
        if (full(6)) return;
        put(ON_GOO);
        put(id);
        put(left); put(top); put(right); put(bottom);
    }

    /**
     * The goo shapes the {@link #goo} calls after it draw, melted together over {@code merge} px, the
     * accent into the panels over {@code blend} (0 not), edges {@code edgeSoft} (panels) and
     * {@code dotSoft} (the rest) px soft; {@code glowOver}: the accents' inner glow is left for a
     * {@link #GLOW}. {@code liquid}: the dot the liquid is in (x, y, r; null: none). ({@code fx},
     * {@code fy}): the finger, NaN when up. {@code rimAt}: the dot whose rim rings (x, y, r; null:
     * none), {@code rim} its lobes (4). {@code shapes}: {@link #SHAPE_N} numbers each, as goo.wgsl
     * lists them, {@code count} of them.
     */
    public void pass(float merge, float blend, float edgeSoft, float dotSoft, boolean glowOver, float[] liquid, float fx, float fy, float[] rimAt, float[] rim, float[] shapes, int count) {
        int k = Math.min(count, SHAPES_MAX);
        if (full(21 + k * SHAPE_N)) return;
        put(PASS);
        put(merge); put(blend); put(edgeSoft); put(dotSoft); put(glowOver ? 1f : 0f);
        for (int q = 0; q < 3; q++) put(liquid == null ? 0f : liquid[q]);
        boolean finger = !Float.isNaN(fx) && !Float.isNaN(fy);
        put(finger ? 1f : 0f); put(finger ? fx : 0f); put(finger ? fy : 0f);
        for (int q = 0; q < 3; q++) put(rimAt == null ? 0f : rimAt[q]);
        put(rimAt == null ? 0f : 1f);
        for (int q = 0; q < 4; q++) put(rimAt == null ? 0f : rim[q]);
        put(k);
        floats.position(n);
        floats.put(shapes, 0, k * SHAPE_N);
        n += k * SHAPE_N;
    }

    /** {@code part} ({@link #ALL}...) of the last {@link #pass}, here in the order; {@code add}: light only added (a {@link #GLOW} is by the settings: where the skin is all clear). */
    public void goo(int part, boolean add) {
        if (full(3)) return;
        put(GOO);
        put((float) part); put(add ? 1f : 0f);
    }

    /** How the menu draws and how long its frames take, for the recorder. */
    public String status() { return J.nStatus(handle.now()); }

    /** No room for {@code words} more: that and all after it is left out. */
    private boolean full(int words) {
        over |= n + words > WORDS;
        return over;
    }

    private void put(float v) { floats.put(n++, v); }
    private void put(int v) { ints.put(n++, v); }

    @Override
    public void close() { handle.run(); }

    static final class J {
        private J() {}
        static native long nNew(long fluid);
        static native void nFree(long h);
        @FastNative static native boolean nBind(long h, ByteBuffer words);
        static native String nAttach(long h, android.view.Surface surface, int w, int ht);
        static native void nDetach(long h);
        static native void nOutline(long h, float[] xy);
        static native boolean nPicture(long h, int id, int w, int ht, ByteBuffer pixels);
        static native void nForget(long h, int id);
        static native int nStart(long h);
        static native void nDraw(long h, int words);
        static native String nStatus(long h);
    }
}
