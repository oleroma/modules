package app.swipely.menu

/**
 * Stands in for swipely's SurfaceStir (which steps the dot's surface liquid in a frame): GlowMotion reads
 * only whether it runs and its stir, which the frame scenes set.
 */
object SurfaceStir {
    var live = false
    val state = Stir()
}

class Stir {
    var energy = 0f
}
