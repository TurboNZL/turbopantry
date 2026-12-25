package app.turbopantry

import org.json.JSONArray
import org.json.JSONObject

fun json(vararg pairs: Pair<String, Any?>) = JSONObject().apply { for ((k, v) in pairs) put(k, v ?: JSONObject.NULL) }
fun JSONArray?.objects(): List<JSONObject> = if (this == null) emptyList() else List(length()) { getJSONObject(it) }
fun JSONArray?.words(): List<String> = if (this == null) emptyList() else List(length()) { getString(it) }
/** the text under a name, "" when it is not there */
fun JSONObject.text(k: String): String = if (isNull(k)) "" else optString(k)
fun JSONObject.act(k: String = "act"): JSONObject? = optJSONObject(k)
