package refgen

import app.swipely.gesture.ClickTuning
import app.swipely.gesture.Haptic
import app.swipely.gesture.Patch
import app.swipely.gesture.RatchetSynth
import app.swipely.gesture.SoundFx
import java.io.File

/**
 * Runs spec/click/cases.txt on swipely's click maker (RatchetSynth.fill, SoundFx.noteAt) and writes
 * patches.csv (each filled Patch's fields) and notes.csv (each note, cents).
 */
fun main(args: Array<String>) {
    val dir = File(args.getOrElse(0) { "../click" })
    fun f(x: Float) = java.lang.Float.toString(x)
    val patches = StringBuilder("case,instrument,hz,level,sharp,ring,body,vary,seed,attackMs,hold,releaseMs,wobDepth,wobHz,wobSettleMs,wobOvershoot,wobSquash,wobRingMs,ringK,bodyK,pulses,gap,fade\n")
    val notes = StringBuilder("case,cents\n")
    var n = 0
    for (raw in File(dir, "cases.txt").readLines()) {
        val line = raw.trim()
        if (line.isEmpty() || line.startsWith("#")) continue
        val a = line.split(Regex("\\s+"))
        n++
        when (a[0]) {
            "fill" -> {
                var t = ClickTuning()
                for (kv in a.drop(4)) {
                    val (k, v) = kv.split('=')
                    t = when (k) {
                        "pitchPct" -> t.copy(pitchPct = v.toInt())
                        "pitchNote" -> t.copy(pitchNote = v.toInt())
                        "sharpness" -> t.copy(sharpnessPct = v.toInt())
                        "ring" -> t.copy(ringLevel = v.toInt())
                        "body" -> t.copy(bodyPct = v.toInt())
                        "double" -> t.copy(doublePct = v.toInt())
                        "variation" -> t.copy(variationPct = v.toInt())
                        "contrast" -> t.copy(contrastPct = v.toInt())
                        "wobbleOvershoot" -> t.copy(wobbleOvershootPct = v.toInt())
                        "wobbleSquash" -> t.copy(wobbleSquashPct = v.toInt())
                        "wobbleHz" -> t.copy(wobbleHzTenths = v.toInt())
                        "wobbleSettle" -> t.copy(wobbleSettleMs = v.toInt())
                        "wobbleDepth" -> t.copy(wobbleDepthCents = v.toInt())
                        "octave" -> t.copy(octave = v.toInt())
                        "instrument" -> t.copy(instrument = v)
                        "attack" -> t.copy(attackMs = v.toInt())
                        "hold" -> t.copy(holdPct = v.toInt())
                        "release" -> t.copy(releaseMs = v.toInt())
                        "repeat" -> t.copy(repeatCount = v.toInt())
                        "gap" -> t.copy(repeatGapMs = v.toInt())
                        "fade" -> t.copy(repeatFadePct = v.toInt())
                        else -> error("Unknown key $k")
                    }
                }
                val kind = Haptic.entries[a[1].toInt()]
                val p = Patch()
                RatchetSynth.fill(p, t, kind, a[2].toInt(), a[3].toFloat())
                val (count, gap, fade) = t.pulses()
                patches.append(listOf(n.toString(), p.instrument.toString(), f(p.hz), f(p.level), f(p.sharp), p.ring.toString(),
                    f(p.body), f(p.vary), p.seed.toString(), f(p.attackMs), f(p.hold), f(p.releaseMs), f(p.wobDepth), f(p.wobHz),
                    f(p.wobSettleMs), f(p.wobOvershoot), f(p.wobSquash), f(p.wobRingMs), f(p.ringK), f(p.bodyK),
                    count.toString(), f(gap), f(fade)).joinToString(",")).append('\n')
            }
            "note" -> {
                val fx = SoundFx(melody = a[1], melodyMode = a[2], scale = a[3], stepCents = a[4].toInt(), direction = a[5])
                val c = fx.noteAt(a[6].toInt(), a[7].toInt())
                notes.append("$n,${c?.let { f(it) } ?: ""}\n")
            }
            else -> error("Unknown case ${a[0]}")
        }
    }
    File(dir, "patches.csv").writeText(patches.toString())
    File(dir, "notes.csv").writeText(notes.toString())
}
