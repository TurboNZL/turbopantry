package app.turbopantry

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import okhttp3.Headers.Companion.toHeaders
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONObject
import java.util.concurrent.TimeUnit

/** Carries what the core wants sent. No address and no header is decided here. */
object Wire {
    // a redirect is never followed: the sign-in would go along to wherever it points (Cloudflare Access sends strangers to its own page)
    private val client = OkHttpClient.Builder().connectTimeout(10, TimeUnit.SECONDS).readTimeout(90, TimeUnit.SECONDS).followRedirects(false).build()
    private val stream = client.newBuilder().readTimeout(60, TimeUnit.SECONDS).build() // the server says something every 25 seconds
    /** What pictures of the server need to be let in: its host, and the headers the core gives for them. */
    @Volatile var pass: Pair<String, Map<String, String>> = "" to emptyMap()
    val pictures = OkHttpClient.Builder().addInterceptor { c -> val r = c.request(); val p = pass; c.proceed(if (p.second.isNotEmpty() && r.url.host == p.first) r.newBuilder().apply { p.second.forEach { (k, v) -> header(k, v) } }.build() else r) }.followRedirects(false).build()

    fun headers(o: JSONObject): Map<String, String> = o.keys().asSequence().associateWith { o.getString(it) }
    /** Status and text; 0 when there was no answer. */
    suspend fun send(method: String, url: String, headers: Map<String, String>, body: RequestBody?): Pair<Int, String> = withContext(Dispatchers.IO) {
        try { client.newCall(Request.Builder().url(url).headers(headers.toHeaders()).method(method, body).build()).execute().use { it.code to (it.body?.string().orEmpty()) } } catch (e: Exception) { 0 to (e.message ?: "") }
    }
    fun picture(jpeg: ByteArray): RequestBody = jpeg.toRequestBody("image/jpeg".toMediaType())
    fun pdf(bytes: ByteArray): RequestBody = bytes.toRequestBody("application/pdf".toMediaType())
    fun json(text: String): RequestBody = text.toByteArray().toRequestBody("application/json".toMediaType())

    /** The live stream: calls `heard` with each topic and who changed it, and with "open" when it is back after being away. */
    fun listen(scope: CoroutineScope, url: String, headers: Map<String, String>, pictures: Map<String, String>, waits: List<Long>, heard: suspend (String, String?) -> Unit): Job = scope.launch(Dispatchers.IO) {
        pass = (url.toHttpUrlOrNull()?.host ?: "") to pictures
        var tries = 0; var away = false
        while (isActive) {
            try {
                val call = stream.newCall(Request.Builder().url(url).headers((headers + ("Accept" to "text/event-stream")).toHeaders()).build())
                val stop = launch { try { delay(Long.MAX_VALUE) } finally { call.cancel() } } // reading a line cannot be interrupted, the call can
                try {
                    call.execute().use { r ->
                        if (r.code != 200) throw java.io.IOException("status ${r.code}")
                        if (away) heard("open", null); away = false; tries = 0
                        val lines = r.body!!.source(); var topic = ""; var by: String? = null
                        while (isActive) {
                            val l = lines.readUtf8Line() ?: break
                            if (l.startsWith("event:")) topic = l.substring(6).trim()
                            else if (l.startsWith("data:")) by = runCatching { JSONObject(l.substring(5)).text("by").ifEmpty { null } }.getOrNull()
                            else if (l.isEmpty() && topic.isNotEmpty()) { heard(topic, by); topic = ""; by = null }
                        }
                    }
                } finally { stop.cancel() }
            } catch (e: java.io.IOException) { /* tried again below */ }
            away = true; delay(waits[minOf(tries++, waits.lastIndex)])
        }
    }
}
