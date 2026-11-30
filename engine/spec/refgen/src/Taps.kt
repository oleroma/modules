package refgen

import app.swipely.menu.BounceTaps
import app.swipely.menu.SwingAhead
import java.io.File

/**
 * Runs the spec/taps .txt files through swipely's SwingAhead and BounceTaps (plan, mix) and writes the
 * matching .csv files: one row per input line, the input first.
 */
fun main(args: Array<String>) {
    val dir = File(args.getOrElse(0) { "../taps" })
    fun f(x: Float) = java.lang.Float.toString(x)
    fun lines(name: String) = File(dir, name).readLines().map { it.substringBefore('#').trim() }.filter { it.isNotEmpty() }
        .map { it.split(Regex("\\s+")) }

    val swing = StringBuilder("x,v,wd,sigma,t,zero_in,peak_in,swing_at,place_at\n")
    for (a in lines("swing.txt")) {
        val (x, v, wd, sigma, t) = a.map { it.toFloat() }
        swing.append(a.joinToString(",")).append(',')
            .append(listOf(SwingAhead.zeroIn(x, v, wd, sigma), SwingAhead.peakIn(x, v, wd, sigma),
                SwingAhead.swingAt(x, v, wd, sigma, t), SwingAhead.placeAt(x, v, wd, sigma, t)).joinToString(",") { f(it) }).append('\n')
    }
    File(dir, "swing.csv").writeText(swing.toString())

    val plan = StringBuilder("x,v,hz,settle_ms,follow,snapped,kick,carry,top,n,ms0,level0,ms1,level1,ms2,level2\n")
    for (a in lines("plan.txt")) {
        val x = a[0].toFloat(); val v = a[1].toFloat(); val hz = a[2].toFloat(); val settle = a[3].toFloat()
        val follow = a[4].toFloat(); val snapped = a[5] == "1"; val kick = a[6].toFloat(); val carry = a[7].toFloat(); val top = a[8].toFloat()
        val ms = FloatArray(BounceTaps.MAX)
        val level = FloatArray(BounceTaps.MAX)
        // With a kick, the core as BounceTaps.cue leaves it (kept share, then kicked); without, as it is.
        val keep = if (kick != 0f) carry.coerceIn(0f, 1f) else 1f
        val cx = x * keep
        val cv = if (kick != 0f) BounceTaps.kicked(cx, v * keep, hz, kick, top) else v
        val n = BounceTaps.plan(cx, cv, hz, settle, follow, snapped, ms, level)
        plan.append(a.joinToString(",")).append(',').append(n)
        for (i in 0 until BounceTaps.MAX) plan.append(',').append(f(ms[i])).append(',').append(f(level[i]))
        plan.append('\n')
    }
    File(dir, "plan.csv").writeText(plan.toString())

    val mix = StringBuilder("step_ms,size,each_ms,attack_ms,decay_ms,k,taps,amps\n")
    for (a in lines("mix.txt")) {
        val step = a[0].toInt(); val size = a[1].toInt(); val each = a[2].toFloat(); val attack = a[3].toFloat()
        val decay = a[4].toFloat(); val k = a[5].toFloat()
        val taps = a.drop(6).map { it.toFloat() }
        val n = taps.size / 2
        val at = FloatArray(n) { taps[2 * it] }
        val lv = FloatArray(n) { taps[2 * it + 1] }
        val amps = IntArray(size) { if (it < 3) 200 - 60 * it else 0 }
        BounceTaps.mix(amps, step, n, at, lv, each, attack, decay, k)
        mix.append(a.take(6).joinToString(",")).append(',').append(taps.joinToString(" ")).append(',')
            .append(amps.joinToString(" ")).append(',').append(f(BounceTaps.lengthMs(n, at, each))).append('\n')
    }
    File(dir, "mix.csv").writeText(mix.toString().replace("taps,amps\n", "taps,amps,length_ms\n"))
}
