package org.json

/** Stands in for Android's org.json, which SoundBank.kt names; the reference scenes never read or write JSON. */
class JSONObject() {
    constructor(@Suppress("UNUSED_PARAMETER") json: String) : this()
    fun put(@Suppress("UNUSED_PARAMETER") k: String, @Suppress("UNUSED_PARAMETER") v: Any?): JSONObject = this
    fun optString(@Suppress("UNUSED_PARAMETER") k: String): String = ""
    fun optInt(@Suppress("UNUSED_PARAMETER") k: String, d: Int): Int = d
    fun optBoolean(@Suppress("UNUSED_PARAMETER") k: String, d: Boolean): Boolean = d
    fun optJSONArray(@Suppress("UNUSED_PARAMETER") k: String): JSONArray? = null
}

class JSONArray {
    fun put(@Suppress("UNUSED_PARAMETER") v: Any?): JSONArray = this
    fun length(): Int = 0
    fun optJSONObject(@Suppress("UNUSED_PARAMETER") i: Int): JSONObject? = null
}
