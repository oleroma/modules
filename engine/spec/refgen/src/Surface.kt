package refgen

import app.swipely.menu.Slosh
import app.swipely.menu.SurfaceMotion
import java.io.File

/** Runs spec/slosh/scenes.txt on swipely's Slosh (the goo dot's surface liquid) and writes frames.csv, a row per step. */
fun main(args: Array<String>) {
    val dir = File(args.getOrElse(0) { "../slosh" })
    fun f(x: Float) = java.lang.Float.toString(x)
    val out = StringBuilder(SLOSH_HEADER).append('\n')
    var s = Slosh()
    var m = SurfaceMotion()
    var bvx = 0f
    var bvy = 0f
    var fvx = 0f
    var fvy = 0f
    var switches = 0L
    var grid: Slosh.Grid? = null
    var flat = 0f
    var angle = 0f
    var noise = true
    var scene = ""
    var n = 0
    for (raw in File(dir, "scenes.txt").readLines()) {
        val line = raw.substringBefore('#').trim()
        if (line.isEmpty()) continue
        val w = line.split(Regex("\\s+"))
        val a = w.drop(1)
        when (w[0]) {
            "scene" -> {
                scene = a[0]
                s = Slosh(if (a.size > 1) a[1].toLong() else 11L)
                m = SurfaceMotion()
                bvx = 0f; bvy = 0f; fvx = 0f; fvy = 0f
                switches = 0L
                grid = null
                flat = 0f; angle = 0f
                noise = true
                n = 0
            }
            "motion" -> for (kv in a) {
                val (k, v) = kv.split('=')
                val x = v.toFloat()
                m = when (k) {
                    "slosh" -> m.copy(slosh = x)
                    "settleMs" -> m.copy(settleMs = x)
                    "curve" -> m.copy(curve = x)
                    "inertiaMs" -> m.copy(inertiaMs = x)
                    "drift" -> m.copy(drift = x)
                    "turbulence" -> m.copy(turbulence = x)
                    "finer" -> m.copy(finer = x)
                    "drive" -> m.copy(drive = x)
                    "squash" -> m.copy(squash = x)
                    else -> error("unknown motion $k")
                }
            }
            "body" -> { bvx = a[0].toFloat(); bvy = a[1].toFloat() }
            "finger" -> { fvx = a[0].toFloat(); fvy = a[1].toFloat() }
            "switch" -> switches++
            "grid" -> grid = Slosh.Grid().apply {
                on = true; flowX = a[0].toFloat(); flowY = a[1].toFloat(); spin = a[2].toFloat(); kinetic = a[3].toFloat()
            }
            "nogrid" -> grid = null
            "shape" -> { flat = a[0].toFloat(); angle = a[1].toFloat() }
            "noise" -> noise = a[0] == "1"
            "step" -> repeat(if (a.size > 1) a[1].toInt() else 1) {
                s.step(m, bvx, bvy, fvx, fvy, switches, a[0].toFloat(), noise, grid, flat, angle)
                n++
                out.append(scene).append(',').append(n)
                for (v in floatArrayOf(s.energy, s.driftX, s.driftY, s.driftWay, s.clock, s.slipX, s.slipY, s.spin, s.velX, s.velY,
                    s.flowX, s.flowY, s.offsetX, s.offsetY, s.time, s.warp, s.zoom, s.m00, s.m01, s.m10, s.m11, s.w1x, s.w1y, s.w2x, s.w2y))
                    out.append(',').append(f(v))
                out.append(',').append(if (s.moves(m)) 1 else 0).append('\n')
            }
            else -> error("unknown op: $line")
        }
    }
    File(dir, "frames.csv").writeText(out.toString())
}

const val SLOSH_HEADER = "scene,step,energy,drift_x,drift_y,drift_way,clock,slip_x,slip_y,spin,vel_x,vel_y,flow_x,flow_y," +
    "offset_x,offset_y,time,warp,zoom,m00,m01,m10,m11,w1x,w1y,w2x,w2y,moves"
