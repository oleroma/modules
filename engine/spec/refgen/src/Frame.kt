package refgen

import app.swipely.data.Lamp
import app.swipely.data.Prefs
import app.swipely.menu.AnimQuality
import app.swipely.menu.EngineSleep
import app.swipely.menu.FeedbackEngine
import app.swipely.menu.GlowMotion
import app.swipely.menu.GooBody
import app.swipely.menu.InnerFx
import app.swipely.menu.SurfaceStir
import java.io.File

/**
 * The frame's parts on swipely's own Kotlin: the Lamp, the skin glow (InnerFx, GlowMotion), the
 * engine's sleep (EngineSleep) and the animation quality (AnimQuality). Each file's rows hold their
 * inputs and what swipely gives for them, so the port reads both from the same row. Writes
 * spec/frame/{lamp,shell,fx,convert,motion,sleep,quality}.csv.
 */
fun main(args: Array<String>) {
    val dir = File(args.getOrElse(0) { "../frame" })
    dir.mkdirs()
    fun f(x: Float) = java.lang.Float.toString(x)
    fun o(x: Int?) = x?.toString() ?: "-"
    fun b(x: Boolean) = if (x) "1" else "0"

    // The Lamp: every way its settings come, unset ("-") among them.
    val lamp = StringBuilder("on,color,pct,direction,height,ambient,strength,color_out,x,y,z,ambient_out,shade_x,shade_y,half_x,half_y,half_z\n")
    for (on in listOf<Boolean?>(null, true, false))
        for (color in listOf<Int?>(null, 0x80FF8800.toInt()))
            for (pct in listOf<Int?>(null, 0, 37, 150))
                for (dirDeg in listOf<Int?>(null, 323, 0, 90, -45, 725, 180))
                    for (h in listOf<Int?>(null, 41, 5, 90, 2, 120, 60))
                        for (amb in listOf<Int?>(null, 0, 250)) {
                            val l = Lamp.of(on, color, pct, dirDeg, h, amb)
                            lamp.append(on?.let(::b) ?: "-").append(',').append(o(color)).append(',').append(o(pct)).append(',')
                                .append(o(dirDeg)).append(',').append(o(h)).append(',').append(o(amb)).append(',')
                                .append(f(l.strength)).append(',').append(l.color)
                            for (v in floatArrayOf(l.x, l.y, l.z, l.ambient, l.shadeX, l.shadeY, l.halfX, l.halfY, l.halfZ)) lamp.append(',').append(f(v))
                            lamp.append('\n')
                        }
    File(dir, "lamp.csv").writeText(lamp.toString())

    // The skin's shell: the way through it, its light and what it covers, and the dome.
    val shell = StringBuilder("cz,h,k,n,way,light,cover,dome\n")
    for (cz in floatArrayOf(-0.5f, 0f, 1e-5f, 0.01f, 0.1f, 0.3f, 0.5f, 0.8f, 1f, 1.3f))
        for (h in floatArrayOf(0f, 0.0005f, 0.002f, 0.08f, 0.4f, 1f, 2f))
            for (k in floatArrayOf(0f, 0.0005f, 0.9f, 3f))
                for (n in floatArrayOf(0f, 0.5f, 1f, 1.00005f, 1.5f, 2f, 3f, 4f)) {
                    shell.append(f(cz)).append(',').append(f(h)).append(',').append(f(k)).append(',').append(f(n))
                    for (v in floatArrayOf(InnerFx.way(cz, h, n), InnerFx.shellLight(cz, h, k, n), InnerFx.shellCover(cz, h, k, n), InnerFx.domeCos(cz)))
                        shell.append(',').append(f(v))
                    shell.append('\n')
                }
    File(dir, "shell.csv").writeText(shell.toString())

    // A glow's flare: with the body ringing from a snap (bound to the engine), the liquid stirred, both, neither.
    val fx = StringBuilder("thickness,strength,clarity,motion,snap_level,live,stir,tau,clear,animated,gain,thickness_now,flare\n")
    val body = GooBody()
    body.configure(5f, 160f)
    FeedbackEngine.bind(body)
    val fxs = listOf(InnerFx(), InnerFx(0.2f, 1.5f, 0.3f, 0f, 1f), InnerFx(0.9f, 0.7f, 1f, 0f, 0.4f), InnerFx(0.05f, 2f, 1.4f, 0f, 2.5f), InnerFx(0.6f, 1f, -0.2f, 0f, 1f))
    var t = 0L
    for (kick in floatArrayOf(0f, 0.3f, 1f, 3f)) {
        body.reset()
        if (kick > 0f) body.kick(1f, kick)
        for (age in longArrayOf(0L, 40L, 400L)) {
            t += age
            body.advanceTo(t)
            for (live in booleanArrayOf(false, true))
                for (stir in floatArrayOf(0f, 0.005f, 0.4f, 1.2f)) {
                    SurfaceStir.live = live
                    SurfaceStir.state.energy = stir
                    for (x in fxs) {
                        fx.append(f(x.thickness)).append(',').append(f(x.strength)).append(',').append(f(x.clarity)).append(',').append(f(x.motion))
                            .append(',').append(f(FeedbackEngine.snapLevel)).append(',').append(b(live)).append(',').append(f(stir))
                            .append(',').append(f(x.tau)).append(',').append(b(x.clear)).append(',').append(b(x.animated))
                            .append(',').append(f(x.gain())).append(',').append(f(x.thicknessNow())).append(',').append(f(GlowMotion.flare())).append('\n')
                    }
                }
        }
    }
    File(dir, "fx.csv").writeText(fx.toString())

    // The old settings' conversions, the slider's steps, and the lamp's old brightness.
    val conv = StringBuilder("what,a,b,c,d,out\n")
    for (depth in intArrayOf(-5, 0, 10, 37, 100, 140)) for (fall in intArrayOf(-3, 0, 25, 100, 130))
        conv.append("thicknessOf,$depth,$fall,0,0,${InnerFx.thicknessOf(depth, fall)}\n")
    for (add in booleanArrayOf(false, true)) for (fall in intArrayOf(-3, 0, 25, 100, 130))
        conv.append("clarityOf,${b(add)},$fall,0,0,${InnerFx.clarityOf(add, fall)}\n")
    for (st in intArrayOf(-10, 0, 40, 100, 250)) for (fall in intArrayOf(0, 50, 100)) for (alpha in intArrayOf(-1, 0, 128, 255, 300)) for (top in intArrayOf(100, 300))
        conv.append("glowOf,$st,$fall,$alpha,$top,${InnerFx.glowOf(st, fall, alpha, top)}\n")
    for (fall in intArrayOf(-3, 0, 25, 100, 130)) for (hot in intArrayOf(-1, 0, 30, 100, 120))
        conv.append("falloffOf,$fall,$hot,0,0,${InnerFx.falloffOf(fall, hot)}\n")
    for (pm in intArrayOf(-5, 0, 2, 3, 7, 10, 14, 15, 16, 25, 80, 399, 400, 1000)) conv.append("thicknessStep,$pm,0,0,0,${InnerFx.thicknessStep(pm)}\n")
    for (alpha in intArrayOf(-4, 0, 1, 2, 127, 128, 200, 254, 255, 256)) conv.append("pctOf,$alpha,0,0,0,${Lamp.pctOf(alpha)}\n")
    File(dir, "convert.csv").writeText(conv.toString())

    // GlowMotion's frames: their lengths, the finger, and item switches.
    val motion = StringBuilder("now,fx,fy,hovered,dt,frame_id,switches,x,y,last_now\n")
    val frames = listOf(
        Triple(1000L, Float.NaN to Float.NaN, -1L), Triple(1016L, 10f to 20f, 3L), Triple(1033L, 11f to 22f, 3L),
        Triple(1040L, 12f to 25f, 4L), Triple(1300L, 12f to 25f, 5L), Triple(1300L, 13f to 26f, -1L), Triple(1301L, 14f to 26f, 6L),
        Triple(990L, Float.NaN to 1f, 7L), Triple(1100L, 0f to 0f, 7L), Triple(1108L, 1f to 0f, -1L), Triple(1116L, 1f to 0f, 2L),
    )
    for ((now, p, hov) in frames) {
        GlowMotion.frame(now, p.first, p.second, hov)
        motion.append("$now,${f(p.first)},${f(p.second)},$hov,${f(GlowMotion.dt)},${GlowMotion.frameId},${GlowMotion.switches},${f(GlowMotion.x)},${f(GlowMotion.y)},${GlowMotion.now}\n")
    }
    File(dir, "motion.csv").writeText(motion.toString())

    // The engine's sleep: its energy, then a run of frames, pushes, moves and skips.
    val sleep = StringBuilder("op,a,b,c,d,e,out,state,level\n")
    for (bd in floatArrayOf(-1f, 0f, 1e-6f, 2e-5f, 0.01f, Float.NaN)) for (st in floatArrayOf(-0.1f, 0f, 0.0005f, 0.02f))
        for (fl in floatArrayOf(-0.01f, 0f, 0.001f, 0.1f)) for (ft in floatArrayOf(0f, 0.01f, 0.5f)) for (dr in booleanArrayOf(false, true))
            sleep.append("energy,${f(bd)},${f(st)},${f(fl)},${f(ft)},${b(dr)},${f(EngineSleep.energy(bd, st, fl, ft, dr))},0,0\n")
    EngineSleep.reset()
    fun state() = "${EngineSleep.state},${f(EngineSleep.level)}"
    val ops = listOf(
        "frame 1 1000 0 0.5 0", "frame 1 1000 0 2 0", "frame 1 1001 0 0.1 0", "frame 2 1100 0 0.5 0", "frame 3 1350 0 0.5 1", "frame 4 1400 0 0.5 0",
        "frame 5 1500 1 0.1 0", "frame 6 1700 0 0.1 0", "frame 7 1850 0 0.1 1", "frame 9 1900 0 0.1 0", "frame 10 2000 0 0.1 0",
        "frame 11 2250 0 0.1 0", "input 2300", "frame 12 2301 0 0.1 0", "frame 13 2700 0 0.1 0", "frame 14 1000 0 0.1 0",
        "frame 15 1600 0 0.1 0", "frame 15 1600 0 3 0", "frame 15 1600 0 0.1 1",
        "moved 10 10 20", "moved 10.5 10 20", "moved 11.1 10 20", "moved 11.6 10.4 20", "moved 11.6 10.4 0", "moved 13 10.4 0.5",
        "skip 20", "resumes 19", "resumes 20", "resumes 21", "resumes 22", "skip 30", "resumes 31",
        "reset", "resumes 31", "moved 0 0 10", "frame 40 5000 0 0.2 1", "frame 41 5400 0 0.2 1", "frame 41 5400 0 0.2 0",
    )
    for (op in ops) {
        val w = op.split(' ')
        val out = when (w[0]) {
            "frame" -> EngineSleep.frame(w[1].toLong(), w[2].toLong(), w[3] == "1", w[4].toFloat(), w[5] == "1").toString()
            "input" -> { EngineSleep.input(w[1].toLong()); "-" }
            "moved" -> b(EngineSleep.moved(w[1].toFloat(), w[2].toFloat(), w[3].toFloat()))
            "skip" -> { EngineSleep.skip(w[1].toLong()); "-" }
            "resumes" -> b(EngineSleep.resumes(w[1].toLong()))
            "reset" -> { EngineSleep.reset(); "-" }
            else -> error(op)
        }
        val args = (w.drop(1) + List(5) { "0" }).take(5).joinToString(",")
        sleep.append("${w[0]},$args,$out,${state()}\n")
    }
    File(dir, "sleep.csv").writeText(sleep.toString())

    // The animation quality: each mode, Custom with its sliders in and out of range, and the detail offered.
    val q = StringBuilder("mode,fps,hz,sparkle,cells,fps_cap,liquid_hz,sparkles,liquid_cells,rim_lobes,liquid_rim,idle_fps,idle_period_ms,liquid_step_ms,frame_period_ms\n")
    val customs = listOf(intArrayOf(120, 60, 100, 40), intArrayOf(5, 5, 5, 10), intArrayOf(200, 200, 200, 200), intArrayOf(45, 33, 70, 50), intArrayOf(60, 120, 10, 57),
        intArrayOf(119, 119, 99, 44), intArrayOf(10, 10, 10, 24), intArrayOf(90, 75, 55, 72))
    for (mode in listOf(AnimQuality.BATTERY, AnimQuality.BALANCED, AnimQuality.SMOOTH, AnimQuality.CUSTOM, "unknown"))
        for (c in if (mode == AnimQuality.CUSTOM) customs else customs.take(1)) {
            val p = Prefs().apply { animQuality = mode; animFpsCap = c[0]; animLiquidHz = c[1]; animSparklePct = c[2]; animLiquidCells = c[3] }
            AnimQuality.read(p)
            val a = AnimQuality
            q.append("$mode,${c[0]},${c[1]},${c[2]},${c[3]},${a.fpsCap},${a.liquidHz},${f(a.sparkles)},${a.liquidCells},${a.rimLobes},${b(a.liquidRim)},${a.idleFps},")
                .append("${f(a.idlePeriodMs)},${a.liquidStepMs},${f(a.framePeriodMs)}\n")
        }
    File(dir, "quality.csv").writeText(q.toString())
}
