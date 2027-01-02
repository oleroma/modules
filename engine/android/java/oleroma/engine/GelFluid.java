package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.nio.IntBuffer;

/**
 * The goo dot's liquid (engine/rust {@code fluid::FluidCore}, a port of swipely's {@code FluidCore}:
 * its height field, flow, ink, flakes and glints). The app writes a step's input into the slots
 * below ({@link #put}, {@link #putInt}), calls {@link #step}, then reads what it gives ({@link #out},
 * {@link #outInt}) and copies the maps it drew ({@link #map}). One thread at a time: the step is the
 * liquid thread's.
 *
 * <p>An app whose dot is a {@link GelDot} gives it this liquid and never steps it itself.
 */
public final class GelFluid implements AutoCloseable {
    // Input slots, each four bytes: a float, or an int where the name says so.
    /** The dot: cx, cy, r, shape (int: 1 rounded, 2 squircle, 3 icon), squash, angle. */
    public static final int CX = 0, CY = 1, R = 2, SHAPE = 3, SQUASH = 4, ANGLE = 5;
    /**
     * The look, {@code FluidLook}'s fields in order from {@code LOOK}: density, brightness, size,
     * twinkle, ink, inkPour, inkDiffusion, flakeGloss, flakeReflect, flakeGlow, halfX, halfY, halfZ,
     * pearl, surfaceFromLiquid, compress, seeThrough, then the ints depthGlow, flowGlow, flowClear
     * (0 or 1), then cloud.
     */
    public static final int LOOK = 6, DEPTH_GLOW = LOOK + 17, FLOW_GLOW = LOOK + 18, FLOW_CLEAR = LOOK + 19, CLOUD = LOOK + 20;
    /** {@code LiquidMotion}'s fields in order: slosh, settleMs, curve, inertiaMs, drift, turbulence, finer, drive, squash. */
    public static final int MOTION = 27;
    public static final int PARTS_MAX = 8;
    /** How many parts (int), then the parts, six floats each. */
    public static final int PART_N = 36, PARTS = 37;
    public static final int BASE_COLOR = PARTS + 6 * PARTS_MAX, INK_COLOR = BASE_COLOR + 1, SPARKLES = BASE_COLOR + 2,
        FINGER_X = BASE_COLOR + 3, FINGER_Y = BASE_COLOR + 4, FINGER_VX = BASE_COLOR + 5, FINGER_VY = BASE_COLOR + 6,
        BODY_VX = BASE_COLOR + 7, BODY_VY = BASE_COLOR + 8;
    public static final int TICKS = 8;
    public static final int TICK_AX = BODY_VY + 1, TICK_AY = TICK_AX + TICKS, TICK_N = TICK_AY + TICKS;
    public static final int DRIFT_X = TICK_N + 1, DRIFT_Y = TICK_N + 2, DRIFT_WAY = TICK_N + 3, DT = TICK_N + 4, SLOW = TICK_N + 5;
    /** Ints: the grid's cells across, and the fresh and forget flags (0 or 1). */
    public static final int CELLS = TICK_N + 6, FRESH = TICK_N + 7, FORGET = TICK_N + 8;
    /** Four floats, then the int wantPush. */
    public static final int RIM = TICK_N + 9, WANT_PUSH = RIM + 4;
    /** Device px a dp (the graphics chip's layer is reckoned in dp). */
    public static final int DENSITY = WANT_PUSH + 1;
    /**
     * The icons lying on the liquid: how many (int), then each one's middle and radius (x, y, r:
     * px) and its outline's id (int, {@link #iconMask}; 0 round), up to {@link #ICONS_MAX}. The
     * water over them stands as the Liquid settings' Text depth says ({@link #values}; graphics
     * chip only).
     */
    public static final int ICONS_MAX = 12, ICON_N = DENSITY + 1, ICONS = ICON_N + 1;
    /**
     * Int: 1 when more steps follow this one this frame, so its maps aren't drawn into the
     * pictures given to {@link #maps} (only the frame's last step's are); 0 draws them.
     */
    public static final int MAPS_LATER = ICONS + 4 * ICONS_MAX;
    public static final int IN = MAPS_LATER + 1;

    // What a step gives, from IN.
    public static final int INK_UNREST = IN, REACH = IN + 1, TOP = IN + 2, SWIRL = IN + 3, FLOW_X = IN + 4, FLOW_Y = IN + 5,
        CORE_X = IN + 6, CORE_Y = IN + 7, KINETIC = IN + 8, CURL = IN + 9, SHEAR = IN + 10, PUSH = IN + 11;
    /** Ints: the cells, the drawn maps' bits ({@link #GLINTS} ...), the glint and wall event counts. */
    public static final int OUT_CELLS = IN + 17, DRAWN = IN + 18, GLINT_N = IN + 19, WALL_N = IN + 20;
    public static final int EVENTS_MAX = 6;
    /** Each {@link #EVENTS_MAX} pairs. */
    public static final int GLINT_EV = IN + 21, WALL_EV = GLINT_EV + 2 * EVENTS_MAX;
    /**
     * The surface liquid after the step, as the engine pushed the liquid (Oryx's): its clock,
     * offset x and y, warp, zoom, swirl clock, turn (m00, m01, m10, m11) and waves (w1x, w1y, w2x,
     * w2y): the goo look's {@code surf} time, {@code surfM}, {@code surfK}, {@code surfD} and
     * {@code surfW}. Set once {@link #values} is given.
     */
    public static final int SURFACE = IN + 48, SURFACE_N = 14;
    /**
     * Ints: the newest finished picture of those given to {@link #maps}, its place in them (-1
     * none yet of the liquid as it last started, {@link #FRESH}: show none), and how many were finished (it changes when a newer one is).
     */
    public static final int PIC = IN + 62, PIC_N = IN + 63;
    /** The most pictures {@link #maps} takes. */
    public static final int PICTURES_MAX = 8;
    private static final int MAPS = IN + 64;

    /** The maps, as {@link #DRAWN}'s bits. */
    public static final int GLINTS = 0, HEIGHT = 1, LIQUID = 2, INK = 3;
    public static final int G = 128, MAX_W = 126, MASK_N = 256;
    private static final int[] MAP_AT = {MAPS, MAPS + G * G, MAPS + G * G + MAX_W * MAX_W, MAPS + G * G + 2 * MAX_W * MAX_W};
    /**
     * The icons' dip, for the look to draw at every pixel (its {@code shoal}): {@link #DIP} its
     * version (an int, up by one each time it changes), then where its first spot's corner lies
     * (x, y px), its spots' spacing (px), how many across and down (ints, none 0), how much
     * shallower it takes the water at most (the look's {@code shoal}); its spots ({@link #dip}) are
     * ARGB ints, alpha 255 and red, green and blue how far down it takes the water.
     */
    public static final int DIP = MAPS + G * G + 3 * MAX_W * MAX_W, DIP_X0 = DIP + 1, DIP_Y0 = DIP + 2,
        DIP_STEP = DIP + 3, DIP_COLS = DIP + 4, DIP_ROWS = DIP + 5, DIP_SHOAL = DIP + 6, DIP_MOST = 256;
    private static final int DIP_PX = DIP + 8;
    private static final int SIZE = DIP_PX + DIP_MOST * DIP_MOST;

    /**
     * The maps on the graphics chip, side by side in one picture ({@link #maps}): {@link #ATLAS_W}
     * by {@link #ATLAS_H} texels, each map from its top left corner at {@code ATLAS_AT[map]} across
     * (by {@link #DRAWN}'s order: glints, height, flow, dye), its own size, nothing past it.
     */
    public static final int ATLAS_COLUMN = MAX_W + 2, ATLAS_W = 3 * ATLAS_COLUMN + G, ATLAS_H = G;
    public static final int[] ATLAS_AT = {3 * ATLAS_COLUMN, 2 * ATLAS_COLUMN, 0, ATLAS_COLUMN};

    private static final boolean FAST = Engine.fastCalls();

    private final FloatBuffer f;
    private final IntBuffer i;
    private final IntBuffer maps;
    private final Handle handle;
    @SuppressWarnings("unused")
    private final ByteBuffer keep;

    public GelFluid() {
        Engine.require();
        ByteBuffer bytes = ByteBuffer.allocateDirect(SIZE * 4).order(ByteOrder.nativeOrder());
        f = bytes.asFloatBuffer();
        i = bytes.asIntBuffer();
        maps = bytes.asIntBuffer();
        keep = bytes;
        long h = J.nNew();
        handle = new Handle(h, Restart.FLUID, J::nFree);
        Cleanup.register(this, handle);
        if (!J.nBind(h, bytes)) throw new IllegalStateException("engine state buffer refused");
    }

    public void put(int slot, float v) { f.put(slot, v); }
    public void putInt(int slot, int v) { i.put(slot, v); }
    public void putBool(int slot, boolean v) { i.put(slot, v ? 1 : 0); }

    /** The icon's mask ({@link #MASK_N} square), or null: kept until the next call. */
    public void region(boolean[] mask) {
        if (mask != null && mask.length != MASK_N * MASK_N) throw new IllegalArgumentException("mask " + mask.length);
        J.nRegion(handle.now(), mask);
    }

    /**
     * One step: reads the input slots and writes what it gives. On the graphics chip it may take a
     * few ms at a liquid's start (its first picture: {@link #PIC}): step off the main thread.
     */
    public void step() { J.nStep(handle.now()); }

    public float out(int slot) { return f.get(slot); }
    public int outInt(int slot) { return i.get(slot); }
    public boolean drawn(int map) { return (i.get(DRAWN) & (1 << map)) != 0; }

    /** The first {@code n} values of a map the last step drew into {@code dest}. */
    public void map(int which, int[] dest, int n) {
        maps.position(MAP_AT[which]);
        maps.get(dest, 0, n);
    }

    /** The dip's first {@code n} spots ({@link #DIP}) into {@code dest}, row by row. */
    public void dip(int[] dest, int n) {
        maps.position(DIP_PX);
        maps.get(dest, 0, n);
    }

    /**
     * The liquid moved on the graphics chip from now on (the engine's, Goo lab's): the same input
     * in, the same maps and readings out. Its device is made on a thread of its own, and anew when
     * the phone takes it away; until it is ready a step gives an empty liquid (no picture).
     */
    public void chip() { J.nChip(handle.now()); }

    /**
     * On the graphics chip, each step's maps are drawn from now on into the next of
     * {@code pictures}, a ring (up to {@link #PICTURES_MAX}), on the chip: hardware buffers
     * {@link #ATLAS_W} by {@link #ATLAS_H}, {@code RGBA_8888}, made for sampling and drawing into
     * ({@code USAGE_GPU_SAMPLED_IMAGE | USAGE_GPU_COLOR_OUTPUT}), which the app's renderer samples
     * as hardware bitmaps; {@link #PIC} says which is the newest finished. The maps never pass
     * through the processor; null: none any more. Then {@link #map} gives nothing and
     * {@link #DRAWN} says none.
     */
    public void maps(android.hardware.HardwareBuffer[] pictures) { J.nMaps(handle.now(), pictures); }

    /**
     * The app's settings ({@link GelChip#settings}' values in order): from now on they make the
     * liquid and its look (its layer, base liquid, sparkles, pouring, glow and light; the icons'
     * shallows) and push it (its surface's drift and swirls, {@link #SURFACE}), the input giving
     * only where the dot is, how its body moves, the finger and what pours.
     */
    public boolean values(float[] vals) { return J.nValues(handle.now(), vals); }

    /**
     * Icon {@code id}'s outline (not 0): {@code size} × {@code size} spots of its picture's alpha,
     * row by row. The water over it then stands shallow in its shape. Kept while this lives.
     */
    public void iconMask(int id, int size, byte[] alpha) { J.nIconMask(handle.now(), id, size, alpha); }

    /**
     * The goo look's uniforms as the settings {@code vals} ({@link GelChip#settings}' values in
     * order) make them, the same Oryx's goo is drawn with: four floats each for the uniforms
     * {@code names} (the goo shader's), in that order, then three more: the water's colour and dye
     * (r, g, b, dye), the skin's glow (strength, thickness as a share of a shape's half width,
     * clarity, 0) and its colour (r, g, b, 1); null when {@code vals} aren't the settings. {@code surfF} is
     * (0, 0) when the settings ring the surface round the finger. Only what the settings say: they
     * change only with them.
     */
    public static float[] look(float[] vals, String... names) { return J.nLook(vals, String.join(",", names)); }

    /** Where the liquid runs and how it does, for the recorder. */
    public String status() { return J.nStatus(handle.now()); }

    /** How many flakes the liquid holds. */
    public int sparkleCount() {
        return FAST ? C.nSparkles(handle.now()) : J.nSparkles(handle.now());
    }

    /** The dot that steps it from now on ({@link GelDot}), gone before it is. */
    void ride(Handle dot) { handle.freeWith(dot); }

    /** Whether a dot steps it. */
    boolean ridden() { return handle.holds(); }

    /** The liquid behind, for its menu ({@link GelMenu}). */
    long handle() { return handle.now(); }

    @Override
    public void close() { handle.run(); }

    static final class C {
        private C() {}
        @CriticalNative static native int nSparkles(long h);
    }

    static final class J {
        private J() {}
        static native long nNew();
        static native void nFree(long h);
        @FastNative static native boolean nBind(long h, ByteBuffer io);
        static native void nRegion(long h, boolean[] mask);
        static native void nStep(long h);
        static native int nSparkles(long h);
        static native void nChip(long h);
        static native void nMaps(long h, android.hardware.HardwareBuffer[] pictures);
        static native boolean nValues(long h, float[] vals);
        static native void nIconMask(long h, int id, int size, byte[] alpha);
        static native float[] nLook(float[] vals, String names);
        static native String nStatus(long h);
    }
}
