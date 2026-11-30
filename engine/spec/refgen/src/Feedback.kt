package refgen

import app.swipely.menu.BodyDrive
import app.swipely.menu.FeedbackEngine
import app.swipely.menu.FeedbackEvent
import app.swipely.menu.FeedbackSignals
import app.swipely.menu.GooBody
import java.io.File

/**
 * Runs spec/feedback/scenes.txt on swipely's FeedbackEngine (its finger, frame clock, signals and
 * snap events, with GooBody bodies) and BodyDrive, and writes frames.csv (a row per end/sleep),
 * events.csv (every event written) and drive.csv (a row per drive op). One engine for the whole file,
 * as swipely has one: a scene only names the rows.
 */
fun main(args: Array<String>) {
    val dir = File(args.getOrElse(0) { "../feedback" })
    fun f(x: Float) = java.lang.Float.toString(x)
    val frames = StringBuilder(FRAMES_HEADER).append('\n')
    val events = StringBuilder(EVENTS_HEADER).append('\n')
    val drives = StringBuilder(DRIVE_HEADER).append('\n')
    val e = FeedbackEngine
    val bodies = HashMap<Int, GooBody>()
    val drive = BodyDrive()
    val outX = FloatArray(8)
    val outY = FloatArray(8)
    var scene = ""
    var place = e.events.written
    val ev = FeedbackEvent()
    val sig = FloatArray(FeedbackSignals.N)
    val scratch = FloatArray(FeedbackSignals.N)
    fun row(op: String) {
        e.signals.read(sig, scratch)
        frames.append(scene).append(',').append(op).append(',').append(e.frameMs).append(',').append(f(e.dtMs)).append(',').append(e.frameId)
        for (x in floatArrayOf(e.finger.vx, e.finger.vy, e.finger.speed, e.fingerItems(), e.snapLevel, e.snapGain)) frames.append(',').append(f(x))
        for (x in sig) frames.append(',').append(f(x))
        frames.append('\n')
        while (place != e.events.written) {
            if (e.events.read(place, ev)) events.append(scene).append(',').append(e.frameMs).append(',').append(ev.kind).append(',')
                .append(ev.timeMs).append(',').append(f(ev.size)).append(',').append(f(ev.way)).append('\n')
            place++
        }
    }
    fun driveRow(op: String, n: Int) {
        drives.append(scene).append(',').append(op).append(',').append(f(drive.velX)).append(',').append(f(drive.velY)).append(',')
            .append(drive.frame).append(',').append(drive.pending).append(',').append(n)
        for (i in 0 until 8) drives.append(',').append(f(if (i < n) outX[i] else 0f)).append(',').append(f(if (i < n) outY[i] else 0f))
        drives.append('\n')
    }
    for (raw in File(dir, "scenes.txt").readLines()) {
        val line = raw.substringBefore('#').trim()
        if (line.isEmpty()) continue
        val w = line.split(Regex("\\s+"))
        val a = w.drop(1)
        fun n(i: Int) = a[i].toFloat()
        when (w[0]) {
            "scene" -> scene = a[0]
            "frame" -> e.beginFrame(a[0].toLong())
            "finger" -> e.finger.add(a[0].toLong(), n(1), n(2))
            "lift" -> e.finger.reset()
            "row" -> e.rowStep(n(0), n(1))
            "dot" -> e.dotX = n(0)
            "make" -> bodies[a[0].toInt()] = GooBody()
            "config" -> bodies[a[0].toInt()]!!.configure(n(1), n(2))
            "springs" -> bodies[a[0].toInt()]!!.rimSprings(n(1), n(2), n(3))
            "kick" -> bodies[a[0].toInt()]!!.kick(n(1), n(2), n(3), n(4), a[5].toInt(), a[6] == "1")
            "advance" -> bodies[a[0].toInt()]!!.advanceTo(e.frameMs)
            "bind" -> e.bind(bodies[a[0].toInt()]!!)
            "end" -> {
                e.endFrame(n(0), n(1), n(2), n(3), n(4), n(5))
                row("end")
            }
            "sleep" -> {
                e.sleep()
                row("sleep")
            }
            "dreset" -> { drive.reset(); driveRow("reset", 0) }
            "dmove" -> { drive.move(n(0), n(1), n(2), a[3].toLong()); driveRow("move", 0) }
            "ddrop" -> { drive.drop(); driveRow("drop", 0) }
            "dtake" -> {
                // Into arrays of the asked size from index [from], as the liquid takes them into its own.
                val size = a[0].toInt()
                val from = a.getOrNull(1)?.toInt() ?: 0
                val xs = FloatArray(size)
                val ys = FloatArray(size)
                val k = drive.take(xs, ys, from)
                outX.fill(0f)
                outY.fill(0f)
                for (i in 0 until k) {
                    outX[i] = xs[i]
                    outY[i] = ys[i]
                }
                driveRow("take", k)
            }
            else -> error("unknown op: $line")
        }
    }
    File(dir, "frames.csv").writeText(frames.toString())
    File(dir, "events.csv").writeText(events.toString())
    File(dir, "drive.csv").writeText(drives.toString())
}

const val FRAMES_HEADER = "scene,op,frame_ms,dt_ms,frame_id,finger_vx,finger_vy,finger_speed,finger_items,snap_level,snap_gain," +
    "time,awake,core,core_vel,rim,rim_vel,hz,settle_ms,kicks,way,gain,energy,flow,spin,side,finger,dot_x,core_hz,eddies,shear"
const val EVENTS_HEADER = "scene,frame_ms,kind,time_ms,size,way"
const val DRIVE_HEADER = "scene,op,vel_x,vel_y,frame,pending,n,x0,y0,x1,y1,x2,y2,x3,y3,x4,y4,x5,y5,x6,y6,x7,y7"
