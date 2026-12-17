package oleroma.engine;

import dalvik.annotation.optimization.CriticalNative;

/**
 * The goo dot's physics as it snaps to the next item (engine/rust {@code physics::GooPhysics}, a
 * port of swipely's {@code GooPhysics}): the same values, worked out by the engine from the same
 * settings ({@link #of}), and the same methods. An immutable value, like swipely's data class.
 */
public final class GelPhysics {
    public static final float HZ = 5f;
    public static final float SETTLE_MS = 160f;
    public static final int THROW_PCT = 50;
    public static final float THROW_REF = 6f;
    public static final float THROW_TOP = 2.5f;
    public static final int CARRY_PCT = 100;
    public static final int BUILD_PCT = 400;
    public static final float TENSION_TOP = 1.6f;
    public static final float SKIN_TOP = 2f;
    public static final float SKIN_YIELD_LEAST = 0.2f;
    public static final float RIM3_K = 0.16f;
    public static final float RIM4_K = 0.10f;
    public static final float BREATH_K = 0.12f;
    public static final int LIQUID_RIM_PCT = 40;

    /** A setting left unset (Kotlin's {@code null}), as the engine's calls take it. */
    static final int NULL = Integer.MIN_VALUE;

    private static final boolean FAST = Engine.fastCalls();

    private final float overshoot;
    private final float squash;
    private final float hz;
    private final float settleMs;
    private final float throwK;
    private final float carry;
    private final float buildTop;
    private final float tension;
    private final float modeDamp;
    private final float rim;
    private final float breath;
    private final float liquidRim;
    private final float skinTension;

    public GelPhysics(float overshoot, float squash, float hz, float settleMs, float throwK, float carry, float buildTop, float tension, float modeDamp, float rim, float breath, float liquidRim, float skinTension) {
        this.overshoot = overshoot;
        this.squash = squash;
        this.hz = hz;
        this.settleMs = settleMs;
        this.throwK = throwK;
        this.carry = carry;
        this.buildTop = buildTop;
        this.tension = tension;
        this.modeDamp = modeDamp;
        this.rim = rim;
        this.breath = breath;
        this.liquidRim = liquidRim;
        this.skinTension = skinTension;
    }

    public float getOvershoot() { return overshoot; }
    public float getSquash() { return squash; }
    public float getHz() { return hz; }
    public float getSettleMs() { return settleMs; }
    public float getThrowK() { return throwK; }
    public float getCarry() { return carry; }
    public float getBuildTop() { return buildTop; }
    public float getTension() { return tension; }
    public float getModeDamp() { return modeDamp; }
    public float getRim() { return rim; }
    public float getBreath() { return breath; }
    public float getLiquidRim() { return liquidRim; }
    public float getSkinTension() { return skinTension; }

    /** The 13 values in this order, as the trail's calls pass them to the engine. */
    float[] values() {
        return new float[] {overshoot, squash, hz, settleMs, throwK, carry, buildTop, tension, modeDamp, rim, breath, liquidRim, skinTension};
    }

    void writeTo(java.nio.FloatBuffer b, int at) {
        b.put(at + 0, overshoot);
        b.put(at + 1, squash);
        b.put(at + 2, hz);
        b.put(at + 3, settleMs);
        b.put(at + 4, throwK);
        b.put(at + 5, carry);
        b.put(at + 6, buildTop);
        b.put(at + 7, tension);
        b.put(at + 8, modeDamp);
        b.put(at + 9, rim);
        b.put(at + 10, breath);
        b.put(at + 11, liquidRim);
        b.put(at + 12, skinTension);
    }

    /** How much of the liquid's push a skin this tight lets through, 1 with no skin, down to {@link #SKIN_YIELD_LEAST}. */
    public float getSkinYield() {
        return FAST ? C.nSkinYield(hz, tension, skinTension) : J.nSkinYield(hz, tension, skinTension);
    }

    /** How many lobes a snap rings the rim in at most (2: only its squash), as the animation quality allows. */
    public int lobes(int most) {
        return FAST ? C.nLobes(rim, squash, most) : J.nLobes(rim, squash, most);
    }

    /** How hard a snap kicks the body next to a plain one (1), the finger moving {@code itemsPerS} items a second (NaN: plain). */
    public float throwGain(float itemsPerS) {
        return FAST ? C.nThrowGain(throwK, itemsPerS) : J.nThrowGain(throwK, itemsPerS);
    }

    /**
     * The gel body of these settings (%), as swipely's {@code GooPhysics.of}; null when it neither swings
     * nor squashes. A null setting is unset, as in swipely.
     */
    public static GelPhysics of(Integer elasticity, Integer softness, Integer stiffness, Integer damping, Integer density,
            Integer throwPct, Integer carryPct, Integer buildPct, Integer tensionPct, Integer viscosityStep, Integer rimPct,
            Integer compressPct, Integer liquidRimPct, Integer skinPct) {
        Engine.require();
        int[] s = {n(elasticity), n(softness), n(stiffness), n(damping), n(density), n(throwPct), n(carryPct), n(buildPct),
                n(tensionPct), n(viscosityStep), n(rimPct), n(compressPct), n(liquidRimPct), n(skinPct)};
        float[] v = new float[13];
        if (!J.nOf(s, v)) return null;
        return new GelPhysics(v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8], v[9], v[10], v[11], v[12]);
    }

    /**
     * The gel body as the engine's settings make it ({@code Host::physics}): {@code vals} the engine's
     * settings in their order (the Gel body group, with the liquid's Viscosity, Gravity and Skin
     * tightness), and an item's own settings over them, as {@link #of}'s (null: the engine's).
     * Null when it neither swings nor squashes.
     */
    public static GelPhysics ofEngine(float[] vals, Integer elasticity, Integer softness, Integer stiffness, Integer damping,
            Integer density, Integer throwPct, Integer carryPct, Integer buildPct, Integer tensionPct, Integer viscosityStep,
            Integer rimPct, Integer compressPct, Integer liquidRimPct, Integer skinPct) {
        Engine.require();
        int[] s = {n(elasticity), n(softness), n(stiffness), n(damping), n(density), n(throwPct), n(carryPct), n(buildPct),
                n(tensionPct), n(viscosityStep), n(rimPct), n(compressPct), n(liquidRimPct), n(skinPct)};
        float[] v = new float[13];
        if (!J.nOfEngine(vals, s, v)) return null;
        return new GelPhysics(v[0], v[1], v[2], v[3], v[4], v[5], v[6], v[7], v[8], v[9], v[10], v[11], v[12]);
    }

    public static float skinOf(Integer pct) { return FAST ? C.nSkinOf(n(pct)) : J.nSkinOf(n(pct)); }
    public static float skinTensionOf(Integer skinPct, Integer density) {
        return FAST ? C.nSkinTensionOf(n(skinPct), n(density)) : J.nSkinTensionOf(n(skinPct), n(density));
    }
    public static float tensionOf(Integer tensionPct, Integer density) {
        return FAST ? C.nTensionOf(n(tensionPct), n(density)) : J.nTensionOf(n(tensionPct), n(density));
    }
    public static float modeDampOf(Integer step) { return FAST ? C.nModeDampOf(n(step)) : J.nModeDampOf(n(step)); }
    public static float hzOf(Integer stiffness, Integer density) {
        return FAST ? C.nHzOf(n(stiffness), n(density)) : J.nHzOf(n(stiffness), n(density));
    }
    public static float settleOf(Integer damping) { return FAST ? C.nSettleOf(n(damping)) : J.nSettleOf(n(damping)); }

    private static int n(Integer v) {
        return v == null ? NULL : v;
    }

    @Override
    public boolean equals(Object other) {
        if (this == other) return true;
        if (!(other instanceof GelPhysics)) return false;
        GelPhysics o = (GelPhysics) other;
        return Float.compare(overshoot, o.overshoot) == 0 && Float.compare(squash, o.squash) == 0 && Float.compare(hz, o.hz) == 0 && Float.compare(settleMs, o.settleMs) == 0 && Float.compare(throwK, o.throwK) == 0 && Float.compare(carry, o.carry) == 0 && Float.compare(buildTop, o.buildTop) == 0 && Float.compare(tension, o.tension) == 0 && Float.compare(modeDamp, o.modeDamp) == 0 && Float.compare(rim, o.rim) == 0 && Float.compare(breath, o.breath) == 0 && Float.compare(liquidRim, o.liquidRim) == 0 && Float.compare(skinTension, o.skinTension) == 0;
    }

    @Override
    public int hashCode() {
        int h = 0;
        h = 31 * h + Float.hashCode(overshoot);
        h = 31 * h + Float.hashCode(squash);
        h = 31 * h + Float.hashCode(hz);
        h = 31 * h + Float.hashCode(settleMs);
        h = 31 * h + Float.hashCode(throwK);
        h = 31 * h + Float.hashCode(carry);
        h = 31 * h + Float.hashCode(buildTop);
        h = 31 * h + Float.hashCode(tension);
        h = 31 * h + Float.hashCode(modeDamp);
        h = 31 * h + Float.hashCode(rim);
        h = 31 * h + Float.hashCode(breath);
        h = 31 * h + Float.hashCode(liquidRim);
        h = 31 * h + Float.hashCode(skinTension);
        return h;
    }

    @Override
    public String toString() {
        return "GelPhysics(" + "overshoot=" + overshoot + ", " + "squash=" + squash + ", " + "hz=" + hz + ", " + "settleMs=" + settleMs + ", " + "throwK=" + throwK + ", " + "carry=" + carry + ", " + "buildTop=" + buildTop + ", " + "tension=" + tension + ", " + "modeDamp=" + modeDamp + ", " + "rim=" + rim + ", " + "breath=" + breath + ", " + "liquidRim=" + liquidRim + ", " + "skinTension=" + skinTension + ")";
    }

    static final class C {
        private C() {}
        @CriticalNative static native float nSkinYield(float hz, float tension, float skinTension);
        @CriticalNative static native int nLobes(float rim, float squash, int most);
        @CriticalNative static native float nThrowGain(float throwK, float itemsPerS);
        @CriticalNative static native float nSkinOf(int pct);
        @CriticalNative static native float nSkinTensionOf(int skinPct, int density);
        @CriticalNative static native float nTensionOf(int tensionPct, int density);
        @CriticalNative static native float nModeDampOf(int step);
        @CriticalNative static native float nHzOf(int stiffness, int density);
        @CriticalNative static native float nSettleOf(int damping);
    }

    static final class J {
        private J() {}
        static native boolean nOf(int[] settings, float[] out);
        static native boolean nOfEngine(float[] vals, int[] settings, float[] out);
        static native float nSkinYield(float hz, float tension, float skinTension);
        static native int nLobes(float rim, float squash, int most);
        static native float nThrowGain(float throwK, float itemsPerS);
        static native float nSkinOf(int pct);
        static native float nSkinTensionOf(int skinPct, int density);
        static native float nTensionOf(int tensionPct, int density);
        static native float nModeDampOf(int step);
        static native float nHzOf(int stiffness, int density);
        static native float nSettleOf(int damping);
    }
}
