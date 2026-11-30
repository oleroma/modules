package refgen

import app.swipely.menu.GooBody
import java.io.File

/** Runs spec/body/scenes.txt on swipely's GooBody and writes spec/body/<scene>.csv. */
fun main(args: Array<String>) {
    val dir = File(args.getOrElse(0) { "../body" })
    val lines = File(dir, "scenes.txt").readLines()
    var body = GooBody()
    var now = 0L
    var name: String? = null
    val rows = StringBuilder()
    fun flush() {
        name?.let { File(dir, "$it.csv").writeText(rows.toString()) }
        rows.setLength(0)
    }
    fun f(x: Float) = java.lang.Float.toString(x)
    for (raw in lines) {
        val line = raw.substringBefore('#').trim()
        if (line.isEmpty()) continue
        val w = line.split(Regex("\\s+"))
        val a = w.drop(1)
        fun n(i: Int) = a[i].toFloat()
        when (w[0]) {
            "scene" -> {
                flush()
                name = a[0]
                body = GooBody()
                now = 0L
                body.advanceTo(now)
                rows.append(HEADER).append('\n')
            }
            "configure" -> body.configure(n(0), n(1))
            "springs" -> body.rimSprings(n(0), n(1), n(2))
            "kick" -> body.kick(n(0), n(1), n(2), n(3), a[4].toInt(), a[5] == "1")
            "push" -> body.push(FloatArray(GooBody.RIMS + 1) { n(it) })
            "tug" -> body.tug(n(0))
            "reset" -> body.reset()
            "frame" -> repeat(if (a.size > 1) a[1].toInt() else 1) {
                now += a[0].toLong()
                body.advanceTo(now)
                val b = body
                rows.append(now).append(',').append(f(b.swing)).append(',').append(f(b.swingVel))
                    .append(',').append(f(b.flat)).append(',').append(f(b.flatVel))
                for (k in 0 until GooBody.RIMS) rows.append(',').append(f(b.rim[k]))
                for (k in 0 until GooBody.RIMS) rows.append(',').append(f(b.rimVel[k]))
                rows.append(',').append(if (b.awake) 1 else 0).append(',').append(f(b.energy))
                    .append(',').append(f(b.level)).append(',').append(f(b.rimHz)).append('\n')
            }
            else -> error("unknown op: $line")
        }
    }
    flush()
}

const val HEADER = "t_ms,swing,swing_vel,flat,flat_vel,rim0,rim1,rim2,rim3,rim4,rim_vel0,rim_vel1,rim_vel2,rim_vel3,rim_vel4,awake,energy,level,rim_hz"
