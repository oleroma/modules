package app.swipely.data

/** Stands in for swipely's Prefs (Android settings): only what AnimQuality reads, set by the frame scenes. */
class Prefs {
    var animQuality = "balanced"
    var animFpsCap = 120
    var animLiquidHz = 60
    var animSparklePct = 100
    var animLiquidCells = 40
}
