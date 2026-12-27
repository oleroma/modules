package oleroma.engine;

/**
 * How much the engine has worked, to see what the app's effects ask of the battery: totals since the
 * app started. {@link #now} reads them; {@link #since} takes the difference between two readings,
 * such as from the screen going off to it coming on, or the last minute. Reading wakes nothing and
 * the engine counts all the time, so the app only keeps the readings it wants to compare.
 */
public final class Work {
    /** Steps of the liquid taken on the graphics chip. */
    public final long steps;
    /** Steps the liquid, at rest, was asked for and didn't need. */
    public final long rests;
    /** Cells stepped, all the steps' grids together. */
    public final long cells;
    /** Time the app's threads spent handing those steps to the graphics chip, ns. */
    public final long stepNs;
    /** Steps timed on the graphics chip (one in eight), and how long it took over them, ns. */
    public final long timed, timedNs;
    /** Sound mixed, frames (48,000 a second): silence too, for as long as the output is open. */
    public final long soundFrames;
    /** Time spent mixing it, ns. */
    public final long soundNs;

    /** How many counts there are (engine {@code work::COUNTS}, in its order). */
    private static final int N = 8;
    private static final double SOUND_RATE = 48_000;

    private Work(long[] v) {
        steps = v[0];
        rests = v[1];
        cells = v[2];
        stepNs = v[3];
        timed = v[4];
        timedNs = v[5];
        soundFrames = v[6];
        soundNs = v[7];
    }

    private long[] values() {
        return new long[] {steps, rests, cells, stepNs, timed, timedNs, soundFrames, soundNs};
    }

    /** The totals so far; null when the engine isn't loaded, or is a file too old to count. */
    public static Work now() {
        if (!Engine.available()) return null;
        long[] v = new long[N];
        try {
            J.nRead(v);
        } catch (UnsatisfiedLinkError old) {
            return null;
        }
        return new Work(v);
    }

    /** What was added since {@code before}. */
    public Work since(Work before) {
        long[] v = values(), was = before.values();
        for (int k = 0; k < N; k++) v[k] -= was[k];
        return new Work(v);
    }

    /** How long the graphics chip took over a step, ms, on average; NaN when none was timed. */
    public double gpuMsAStep() {
        return timed > 0 ? timedNs / 1e6 / timed : Double.NaN;
    }

    /** How long the graphics chip took over all the steps, s, reckoned from those timed; NaN when none was. */
    public double gpuSeconds() {
        return gpuMsAStep() * steps / 1e3;
    }

    /** How long the app's threads took handing over the steps and mixing sound, s. */
    public double cpuSeconds() {
        return (stepNs + soundNs) / 1e9;
    }

    /** How long the app's sound output was open, s. */
    public double soundSeconds() {
        return soundFrames / SOUND_RATE;
    }

    static final class J {
        private J() {}
        static native int nRead(long[] out);
    }
}
