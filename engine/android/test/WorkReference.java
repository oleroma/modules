import oleroma.engine.Work;

/** The engine's work counts reach Java, and two readings compare. */
public class WorkReference {
    public static void main(String[] a) {
        Work before = Work.now();
        check(before != null, "the engine counts");
        Work w = Work.now().since(before);
        check(w.steps == 0 && w.soundFrames == 0, "nothing ran in between");
        check(Double.isNaN(w.gpuMsAStep()) && Double.isNaN(w.gpuSeconds()), "nothing timed");
        check(w.cpuSeconds() == 0 && w.soundSeconds() == 0, "no time spent");
        System.out.println("work: the engine's counts reach Java");
    }

    static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }
}
