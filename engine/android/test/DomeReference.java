import oleroma.engine.GooLook;

/** The dome over a shape reaches Java as a bitmap's pixels: a circle's is the round drop, 1 - q^2. */
public class DomeReference {
    static final int N = 48;
    static final float R = 20f;

    public static void main(String[] a) {
        float[] sd = new float[N * N];
        for (int i = 0; i < sd.length; i++) sd[i] = (float) Math.hypot(at(i % N), at(i / N)) - R;
        int[] px = GooLook.dome(sd, N, N);
        for (int i = 0; i < px.length; i++) {
            if (px[i] >>> 24 != 255) throw new AssertionError("a see-through cell");
            if (sd[i] >= 0) continue;
            double h = (px[i] >> 8 & 0xFFFF) / 65535.0 * 1.25 - 0.25;
            double q = (sd[i] + R) / R;
            if (Math.abs(h - (1 - q * q)) > 0.005) throw new AssertionError("height " + h + " at " + q);
        }
        try {
            GooLook.dome(sd, N, N + 1);
        } catch (IllegalArgumentException e) {
            System.out.println("dome: a circle's is the round drop");
            return;
        }
        throw new AssertionError("sizes that don't agree");
    }

    static float at(int i) {
        return i + 0.5f - N / 2f;
    }
}
