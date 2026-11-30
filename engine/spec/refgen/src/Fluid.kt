package refgen

import app.swipely.menu.FluidCore
import app.swipely.menu.FluidInput
import app.swipely.menu.FluidLook
import app.swipely.menu.FluidOutput
import app.swipely.menu.Slosh
import java.io.File
import java.util.zip.CRC32

/**
 * Runs spec/fluid/scenes.txt on swipely's FluidCore (the goo dot's liquid) and writes steps.csv (a
 * row per step: what the frame reads of the liquid, its flashes and wall taps, and a few of its
 * insides) and maps.csv (per `maps` op, each map's CRC-32 and channel sums).
 */
fun main(args: Array<String>) {
    val dir = File(args.getOrElse(0) { "../fluid" })
    fun f(x: Float) = java.lang.Float.toString(x)
    val steps = StringBuilder(STEPS_HEADER).append('\n')
    val maps = StringBuilder(MAPS_HEADER).append('\n')
    var core = FluidCore()
    var inp = FluidInput()
    var out = FluidOutput()
    var scene = ""
    var n = 0
    val drift = listOf("driftX", "driftY", "driftWay").map { Slosh::class.java.getDeclaredField(it).apply { isAccessible = true } }
    for (raw in File(dir, "scenes.txt").readLines()) {
        val line = raw.substringBefore('#').trim()
        if (line.isEmpty()) continue
        val w = line.split(Regex("\\s+"))
        val a = w.drop(1)
        fun x(i: Int) = a[i].toFloat()
        when (w[0]) {
            "scene" -> {
                scene = a[0]
                core = FluidCore()
                inp = FluidInput()
                out = FluidOutput()
                n = 0
            }
            "look" -> for (kv in a) {
                val (k, v) = kv.split('=')
                val l = inp.look
                val m = l.motion
                inp.look = when (k) {
                    "density" -> l.copy(density = v.toFloat())
                    "brightness" -> l.copy(brightness = v.toFloat())
                    "size" -> l.copy(size = v.toFloat())
                    "twinkle" -> l.copy(twinkle = v.toFloat())
                    "ink" -> l.copy(ink = v.toFloat())
                    "inkPour" -> l.copy(inkPour = v.toFloat())
                    "inkDiffusion" -> l.copy(inkDiffusion = v.toFloat())
                    "flakeGlow" -> l.copy(flakeGlow = v.toFloat())
                    "pearl" -> l.copy(pearl = v.toFloat())
                    "surfaceFromLiquid" -> l.copy(surfaceFromLiquid = v.toFloat())
                    "compress" -> l.copy(compress = v.toFloat())
                    "seeThrough" -> l.copy(seeThrough = v.toFloat())
                    "depthGlow" -> l.copy(depthGlow = v == "1")
                    "flowGlow" -> l.copy(flowGlow = v == "1")
                    "flowClear" -> l.copy(flowClear = v == "1")
                    "cloud" -> l.copy(cloud = v.toFloat())
                    "slosh" -> l.copy(motion = m.copy(slosh = v.toFloat()))
                    "settleMs" -> l.copy(motion = m.copy(settleMs = v.toFloat()))
                    "curve" -> l.copy(motion = m.copy(curve = v.toFloat()))
                    "turbulence" -> l.copy(motion = m.copy(turbulence = v.toFloat()))
                    "drive" -> l.copy(motion = m.copy(drive = v.toFloat()))
                    else -> error("unknown look $k")
                }
            }
            "dot" -> {
                inp.cx = x(0); inp.cy = x(1); inp.r = x(2); inp.shape = a[3].toInt(); inp.squash = x(4); inp.angle = x(5)
            }
            "part" -> {
                for (k in 0 until 6) inp.parts[inp.partN * 6 + k] = x(k)
                inp.partN++
            }
            "noparts" -> inp.partN = 0
            "colors" -> {
                inp.baseColor = java.lang.Long.parseLong(a[0], 16).toInt()
                inp.inkColor = java.lang.Long.parseLong(a[1], 16).toInt()
            }
            "sparkles" -> inp.sparkles = x(0)
            "finger" -> { inp.fingerX = x(0); inp.fingerY = x(1); inp.fingerVx = x(2); inp.fingerVy = x(3) }
            "nofinger" -> { inp.fingerX = Float.NaN; inp.fingerY = Float.NaN; inp.fingerVx = 0f; inp.fingerVy = 0f }
            "body" -> { inp.bodyVx = x(0); inp.bodyVy = x(1) }
            "tick" -> {
                inp.tickAx[inp.tickN] = x(0)
                inp.tickAy[inp.tickN] = x(1)
                inp.tickN++
            }
            "drift" -> for (k in 0 until 3) drift[k].setFloat(inp.slosh, x(k))
            "cells" -> inp.cells = a[0].toInt()
            "rim" -> for (k in 0 until 4) inp.rim[k] = x(k)
            "push" -> inp.wantPush = a[0] == "1"
            "fresh" -> inp.fresh = true
            "forget" -> inp.forget = true
            "dt" -> inp.dt = x(0)
            "slow" -> inp.slow = x(0)
            "step" -> repeat(if (a.isNotEmpty()) a[0].toInt() else 1) {
                core.step(inp, out)
                n++
                inp.tickN = 0
                inp.fresh = false
                inp.forget = false
                val o = out
                steps.append(scene).append(',').append(n)
                for (v in floatArrayOf(o.inkUnrest, o.reach, o.top, o.swirl, o.flowX, o.flowY, o.coreX, o.coreY, o.kinetic, o.curl,
                    o.shear)) steps.append(',').append(f(v))
                for (v in o.push) steps.append(',').append(f(v))
                steps.append(',').append(o.cells).append(',')
                    .append(listOf(o.glintsDrawn, o.heightDrawn, o.liquidDrawn, o.inkDrawn).joinToString("") { if (it) "1" else "0" })
                steps.append(',').append(o.glintN).append(',').append(o.wallN)
                for (v in o.glintEv) steps.append(',').append(f(v))
                for (v in o.wallEv) steps.append(',').append(f(v))
                var sx = 0f
                var sy = 0f
                var sp = 0f
                for (k in 0 until core.sparkleCount()) {
                    val px = core.sparkleX(k)
                    if (px.isNaN()) continue
                    sx += px
                    sy += core.sparkleY(k)
                    sp += core.sparklePhase(k)
                }
                steps.append(',').append(core.sparkleCount())
                for (v in floatArrayOf(sx, sy, sp, core.swirlMean(), core.squeezeMean(), core.depthTop(), core.inkTotal(3)))
                    steps.append(',').append(f(v))
                steps.append('\n')
            }
            "maps" -> {
                val o = out
                for ((name, px) in listOf("glints" to o.glints, "height" to o.height, "liquid" to o.liquid, "ink" to o.ink)) {
                    val crc = CRC32()
                    val bytes = java.nio.ByteBuffer.allocate(px.size * 4).order(java.nio.ByteOrder.LITTLE_ENDIAN)
                    for (p in px) bytes.putInt(p)
                    crc.update(bytes.array())
                    val sums = LongArray(4)
                    var nonzero = 0
                    for (p in px) {
                        if (p != 0) nonzero++
                        for (c in 0 until 4) sums[c] += ((p ushr (24 - 8 * c)) and 0xFF).toLong()
                    }
                    maps.append(scene).append(',').append(n).append(',').append(name).append(',').append(crc.value).append(',')
                        .append(nonzero).append(',').append(sums.joinToString(",")).append('\n')
                }
            }
            else -> error("unknown op: $line")
        }
    }
    File(dir, "steps.csv").writeText(steps.toString())
    File(dir, "maps.csv").writeText(maps.toString())
}

val STEPS_HEADER = "scene,step,ink_unrest,reach,top,swirl,flow_x,flow_y,core_x,core_y,kinetic,curl,shear," +
    "push0,push1,push2,push3,push4,push5,cells,drawn,glint_n,wall_n," +
    (0 until 6).joinToString(",") { "glint${it}x,glint${it}k" } + "," + (0 until 6).joinToString(",") { "wall${it}x,wall${it}k" } +
    ",sparkles,sparkle_x,sparkle_y,sparkle_phase,swirl_mean,squeeze_mean,depth_top,ink_total"
const val MAPS_HEADER = "scene,step,map,crc32,nonzero,a,r,g,b"
