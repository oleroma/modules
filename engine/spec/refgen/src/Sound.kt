package refgen

import app.swipely.gesture.GooEffect
import app.swipely.gesture.GooSound
import app.swipely.gesture.Patch
import app.swipely.gesture.SoundBank
import app.swipely.gesture.SynthMixer
import app.swipely.gesture.VoiceRender
import java.io.File
import java.util.zip.CRC32

/**
 * Runs spec/sound/scenes.txt on swipely's sound (SynthMixer and its voices, VoiceRender) and writes
 * blocks.csv (a row per mixed block) and offline.csv (a row per offline note): each its CRC-32 over
 * the samples' bits, little-endian, and a few samples and numbers to find a difference by.
 */
fun main(args: Array<String>) {
    val dir = File(args.getOrElse(0) { "../sound" })
    fun f(x: Float) = java.lang.Float.toString(x)
    fun crc(xs: FloatArray, n: Int): Long {
        val c = CRC32()
        val b = ByteArray(4)
        for (i in 0 until n) {
            val v = java.lang.Float.floatToRawIntBits(xs[i])
            b[0] = v.toByte(); b[1] = (v shr 8).toByte(); b[2] = (v shr 16).toByte(); b[3] = (v shr 24).toByte()
            c.update(b)
        }
        return c.value
    }
    val blocks = StringBuilder(BLOCKS_HEADER).append('\n')
    val offline = StringBuilder(OFFLINE_HEADER).append('\n')
    var scene = ""
    var mixer = SynthMixer()
    var click = ArrayList<GooEffect>()
    var sounds = ArrayList<GooSound>()
    var soundFx = ArrayList<ArrayList<GooEffect>>()
    var n = 0
    var notes = 0
    fun effect(a: List<String>): GooEffect = GooEffect(a[0], a[1], a[2].toInt(), a.getOrElse(3) { GooEffect.CURVE_LINEAR },
        a.getOrElse(4) { "0" }.toInt(), a.getOrElse(5) { "250" }.toInt())
    fun patch(kvs: List<String>): Patch {
        val p = Patch()
        for (kv in kvs) {
            val (k, v) = kv.split('=')
            val x = v.toFloat()
            when (k) {
                "instrument" -> p.instrument = v.toInt()
                "hz" -> p.hz = x
                "level" -> p.level = x
                "pan" -> p.pan = x
                "sharp" -> p.sharp = x
                "ring" -> p.ring = v.toInt()
                "body" -> p.body = x
                "delayMs" -> p.delayMs = x
                "vary" -> p.vary = x
                "seed" -> p.seed = v.toInt()
                "attackMs" -> p.attackMs = x
                "hold" -> p.hold = x
                "releaseMs" -> p.releaseMs = x
                "glideFromHz" -> p.glideFromHz = x
                "glideMs" -> p.glideMs = x
                "wobDepth" -> p.wobDepth = x
                "wobHz" -> p.wobHz = x
                "wobSettleMs" -> p.wobSettleMs = x
                "wobOvershoot" -> p.wobOvershoot = x
                "wobSquash" -> p.wobSquash = x
                "wobRingMs" -> p.wobRingMs = x
                "wobAlone" -> p.wobAlone = v == "1"
                "reverb" -> p.reverb = x
                "ringK" -> p.ringK = x
                "bodyK" -> p.bodyK = x
                "source" -> p.source = v.toInt()
                "kick" -> p.kick = x
                "size" -> p.size = x
                "place" -> p.place = x
                "viscosity" -> p.viscosity = x
                "settleMs" -> p.settleMs = x
                "liquidHold" -> p.liquidHold = x
                else -> error("unknown patch key $k")
            }
        }
        return p
    }
    for (raw in File(dir, "scenes.txt").readLines()) {
        val line = raw.substringBefore('#').trim()
        if (line.isEmpty()) continue
        val w = line.split(Regex("\\s+"))
        val a = w.drop(1)
        when (w[0]) {
            "scene" -> {
                scene = a[0]
                mixer = SynthMixer(if (a.size > 1) a[1].toInt() else 192)
                click = ArrayList()
                sounds = ArrayList()
                soundFx = ArrayList()
                n = 0
                notes = 0
            }
            "settings" -> {
                mixer.maxVoices = a[0].toInt()
                mixer.room = a[1].toFloat()
                mixer.stereo = a[2].toFloat()
                mixer.volume = a[3].toFloat()
                mixer.viscosity = a[4].toFloat()
                mixer.settleMs = a[5].toFloat()
            }
            "click" -> click.add(effect(a))
            "sound" -> {
                sounds.add(GooSound("s${sounds.size}", "s${sounds.size}", a[17] == "1", a[0], a[1], a[2].toInt(), a[3].toInt(), a[4].toInt(),
                    a[5].toInt(), a[6].toInt(), a[7].toInt(), a[8].toInt(), a[9].toInt(), a[10].toInt(), a[11].toInt(), a[12].toInt(),
                    a[13] == "1", a[14].toInt(), a[15].toInt(), emptyList(), a[16].toInt()))
                soundFx.add(ArrayList())
            }
            "fx" -> soundFx.last().add(effect(a))
            "bank" -> mixer.bank = SoundBank(click.toList(), sounds.mapIndexed { i, s -> s.copy(effects = soundFx[i].toList()) })
            "note" -> mixer.start(patch(a))
            "event" -> mixer.event(a[0].toInt(), a[1].toFloat(), a[2].toFloat(), a[3].toFloat())
            "pulse" -> mixer.pulse(a[0].toInt(), a[1].toFloat(), a[2].toFloat())
            "follow" -> mixer.follow(FloatArray(20) { a[1 + it].toFloat() }, a[0].toFloat())
            "liquid" -> mixer.liquid(a[0].toFloat(), a[1].toFloat(), a[2].toFloat())
            "churn" -> mixer.churn(a[0].toFloat(), a[1].toFloat())
            "release" -> mixer.releaseHeld()
            "reset" -> mixer.reset()
            "render" -> repeat(a[0].toInt()) {
                val any = mixer.render(if (a.size > 1) a[1].toFloat() else 1f)
                n++
                val o = mixer.out
                val b = mixer.block
                val wb = mixer.wobble
                blocks.append(scene).append(',').append(n).append(',').append(if (any) 1 else 0).append(',').append(crc(o, 2 * b))
                for (v in floatArrayOf(o[0], o[1], o[b], o[2 * b - 1], wb.core, wb.coreC, wb.s, wb.c,
                    mixer.stir, mixer.flow, mixer.side, mixer.eddies, mixer.shear, mixer.finger))
                    blocks.append(',').append(f(v))
                blocks.append('\n')
            }
            "offline" -> {
                val p = patch(a.drop(1))
                val o = VoiceRender.renderOffline(p, a[0].toFloat())
                notes++
                offline.append(scene).append(',').append(notes).append(',').append(o.size).append(',').append(crc(o, o.size))
                for (v in floatArrayOf(o[0], o[o.size / 4], o[o.size / 2], o[o.size - 1], VoiceRender.lengthMs(p)))
                    offline.append(',').append(f(v))
                offline.append('\n')
            }
            else -> error("unknown op: $line")
        }
    }
    File(dir, "blocks.csv").writeText(blocks.toString())
    File(dir, "offline.csv").writeText(offline.toString())
}

const val BLOCKS_HEADER = "scene,block,sounding,crc,l0,r0,l_mid,r_last,core,core_c,rim_s,rim_c,stir,flow,side,eddies,shear,finger"
const val OFFLINE_HEADER = "scene,note,samples,crc,s0,s_quarter,s_half,s_last,length_ms"
