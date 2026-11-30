package refgen

import app.swipely.menu.AnimQuality
import app.swipely.menu.BounceTaps
import app.swipely.menu.GooPhysics
import app.swipely.menu.GooTrail
import java.io.File

/**
 * Runs spec/trail/scenes.txt on swipely's GooTrail and GooPhysics and writes spec/trail/<scene>.csv,
 * and spec/trail/physics.txt through GooPhysics.of into spec/trail/physics.csv.
 */
fun main(args: Array<String>) {
    val dir = File(args.getOrElse(0) { "../trail" })
    physicsTable(dir)
    var trail = GooTrail()
    var physics: GooPhysics? = null
    var now = 0L
    var name: String? = null
    val rows = StringBuilder()
    val cues = StringBuilder(CUES_HEADER).append('\n')
    val tapMs = FloatArray(BounceTaps.MAX)
    val tapLevel = FloatArray(BounceTaps.MAX)
    fun flush() {
        name?.let { File(dir, "$it.csv").writeText(rows.toString()) }
        rows.setLength(0)
    }
    fun f(x: Float) = java.lang.Float.toString(x)
    for (raw in File(dir, "scenes.txt").readLines()) {
        val line = raw.substringBefore('#').trim()
        if (line.isEmpty()) continue
        val w = line.split(Regex("\\s+"))
        val a = w.drop(1)
        when (w[0]) {
            "scene" -> {
                flush()
                name = a[0]
                trail = GooTrail()
                physics = null
                now = 0L
                AnimQuality.read(app.swipely.data.Prefs().apply { animQuality = AnimQuality.BALANCED })
                rows.append(TRAIL_HEADER).append('\n')
            }
            "physics" -> physics = GooPhysics.of(opt(a[0]), opt(a[1]), opt(a[2]), opt(a[3]), opt(a[4]), opt(a[5]), opt(a[6]),
                opt(a[7]), opt(a[8]), opt(a[9]), opt(a[10]), opt(a[11]), opt(a[12]), opt(a[13]))
            "nophysics" -> physics = null
            // The rim's most lobes, as the quality that allows them: 2 Battery saver, 3 Balanced, 4 Smooth.
            "lobes" -> AnimQuality.read(app.swipely.data.Prefs().apply {
                animQuality = when (a[0].toInt()) { 2 -> AnimQuality.BATTERY; 3 -> AnimQuality.BALANCED; else -> AnimQuality.SMOOTH }
            })
            "reset" -> trail.reset()
            "cue" -> {
                val to = a[0].toInt()
                val follow = a[1].toFloat()
                val delay = if (a.size > 2) a[2].toLong() else 0L
                trail.cue(to, physics, now)
                tapMs.fill(0f)
                tapLevel.fill(0f)
                val n = BounceTaps.take(now + delay, follow, tapMs, tapLevel)
                cues.append(name).append(',').append(now).append(',').append(to).append(',').append(f(follow)).append(',').append(delay)
                    .append(',').append(n)
                for (i in 0 until BounceTaps.MAX) cues.append(',').append(f(tapMs[i])).append(',').append(f(tapLevel[i]))
                cues.append('\n')
            }
            "liquid" -> trail.liquidPush(physics!!, a[0].toFloat(), a[1].toFloat(),
                if (a[4] == "-") null else FloatArray(6) { a[4 + it].toFloat() }, a[2].toFloat(), a[3].toFloat(), AnimQuality.rimLobes)
            "step" -> repeat(if (a.size > 2) a[2].toInt() else 1) {
                now += a[1].toLong()
                val finger = if (a.size > 3) a[3].toFloat() else Float.NaN
                val moving = trail.step(a[0].toInt(), now, physics, finger)
                val t = trail
                val b = t.body
                rows.append(now)
                for (x in floatArrayOf(t.head, t.tail, t.size, t.bounce, t.squash, t.rim3x, t.rim3y, t.rim4x, t.rim4y, t.rimSize,
                    t.headBefore, t.stepMs, t.direction, b.swing, b.flat)) rows.append(',').append(f(x))
                rows.append(',').append(if (b.awake) 1 else 0).append(',').append(if (moving) 1 else 0).append('\n')
            }
            else -> error("unknown op: $line")
        }
    }
    flush()
    File(dir, "cues.csv").writeText(cues.toString())
}

private fun opt(s: String): Int? = if (s == "-") null else s.toInt()

private fun physicsTable(dir: File) {
    fun f(x: Float) = java.lang.Float.toString(x)
    val out = StringBuilder(PHYSICS_HEADER).append('\n')
    for (raw in File(dir, "physics.txt").readLines()) {
        val line = raw.substringBefore('#').trim()
        if (line.isEmpty()) continue
        val a = line.split(Regex("\\s+"))
        val p = GooPhysics.of(opt(a[0]), opt(a[1]), opt(a[2]), opt(a[3]), opt(a[4]), opt(a[5]), opt(a[6]), opt(a[7]),
            opt(a[8]), opt(a[9]), opt(a[10]), opt(a[11]), opt(a[12]), opt(a[13]))
        out.append(a.joinToString(" "))
        if (p == null) {
            out.append(",null\n")
            continue
        }
        out.append(",some")
        for (x in floatArrayOf(p.overshoot, p.squash, p.hz, p.settleMs, p.throwK, p.carry, p.buildTop, p.tension, p.modeDamp,
            p.rim, p.breath, p.liquidRim, p.skinTension, p.skinYield,
            p.throwGain(Float.NaN), p.throwGain(0f), p.throwGain(3f), p.throwGain(6f), p.throwGain(12f), p.throwGain(40f)))
            out.append(',').append(f(x))
        out.append(',').append(p.lobes(2)).append(',').append(p.lobes(3)).append(',').append(p.lobes(4)).append('\n')
    }
    File(dir, "physics.csv").writeText(out.toString())
}

const val TRAIL_HEADER = "t_ms,head,tail,size,bounce,squash,rim3x,rim3y,rim4x,rim4y,rim_size,head_before,step_ms,direction,swing,flat,awake,moving"
const val CUES_HEADER = "scene,t_ms,to,follow,delay_ms,n,ms0,level0,ms1,level1,ms2,level2"
const val PHYSICS_HEADER = "settings,kind,overshoot,squash,hz,settle_ms,throw_k,carry,build_top,tension,mode_damp,rim,breath,liquid_rim,skin_tension,skin_yield,throw_nan,throw_0,throw_3,throw_6,throw_12,throw_40,lobes2,lobes3,lobes4"
