package app.turbopantry

import android.app.Application
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.net.Uri
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray
import org.json.JSONObject
import turbonzl.kit.readPalettes
import java.io.File
import java.util.TimeZone
import java.util.concurrent.Executors

/** A message over the dock, with what takes it back. */
class Said(val text: String, val undo: JSONObject?)

/** The host of the core: tells it what happened, does its deeds and holds the screen it describes. No words and no rules here. */
class Model(private val app: Application) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate) // as long as the app lives
    // one thread for the core, so that everything happens in the order it was done
    private val thread = Executors.newSingleThreadExecutor().asCoroutineDispatcher()
    private val turn = Mutex()
    private val folder = File(app.noBackupFilesDir, "kept").apply { mkdirs() }

    private val hello = JSONObject(Rust.core("hello", "{}"))
    /** What the app says by itself. */
    val words = Words(hello.getJSONObject("words"))
    /** The look while nobody has chosen one. */
    val plain: JSONObject = hello.getJSONObject("look")
    val style get() = look.text("style").ifEmpty { plain.text("style") }
    val palette get() = look.text("palette").ifEmpty { plain.text("palette") }
    val follow get() = look.optBoolean("follow", plain.optBoolean("follow"))

    /** What is to be seen; null until the core has answered the first time. */
    var window by mutableStateOf<JSONObject?>(null); private set
    /** Each page as it was last drawn, for the one that is sliding away. */
    val drawn = mutableStateMapOf<String, JSONObject>()
    var said by mutableStateOf<Said?>(null); private set
    val palettes = readPalettes(app.assets.open("palettes.json").bufferedReader().use { it.readText() })
    var look by mutableStateOf(JSONObject()); private set
    /** Somebody is looking at the app. */
    var seen = false; private set
    private var act: MainActivity? = null
    private var stream: JSONObject? = null; private var live: Job? = null; private var waiting: Job? = null; private var hush: Job? = null
    private var notify = false; private var photo: JSONObject? = null; private var file: JSONObject? = null; private var shared: ByteArray? = null

    init {
        val kept = JSONObject()
        for (f in folder.listFiles().orEmpty()) if (f.extension == "json") runCatching { kept.put(f.nameWithoutExtension, JSONArray("[${f.readText()}]").get(0)) }
        kept.optJSONObject("look")?.let { look = it }; notify = kept.optJSONObject("settings")?.optBoolean("notify") == true
        ask("start", json("kept" to kept))
    }

    /** Asks the core, does what it answers, and draws again. */
    fun ask(name: String, args: JSONObject = JSONObject()) { scope.launch { now(name, args) } }
    private suspend fun now(name: String, args: JSONObject = JSONObject()) {
        val at = System.currentTimeMillis()
        val (deeds, w) = withContext(thread) {
            val r = JSONObject(Rust.core(name, args.put("now", at).put("offset", TimeZone.getDefault().getOffset(at) / 60_000).toString()))
            r.optJSONArray("deeds").objects() to JSONObject(Rust.core("screen", "{}"))
        }
        deeds.forEach(::run); show(w)
    }
    private fun show(w: JSONObject) {
        val key = w.text("key"); if (drawn.size > 12) drawn.keys.filter { it != key && it != window?.text("key") }.forEach(drawn::remove)
        drawn[key] = w.getJSONObject("screen"); window = w
        waiting?.cancel(); val again = w.optDouble("again"); if (!again.isNaN()) waiting = scope.launch { delay((again - System.currentTimeMillis()).toLong().coerceIn(20, 60_000)); waiting = null; now("tick") }
    }
    fun use(a: JSONObject, value: Any?, fields: Map<String, String>) = ask("act", json("act" to a.text("act"), "of" to a.opt("of"), "value" to value, "fields" to JSONObject(fields)))
    /** What is wrong with a code somebody typed, or null. The core answers this at once and changes nothing. */
    fun wrong(code: String): String? = JSONObject(Rust.core("code", json("text" to code).toString())).text("wrong").ifEmpty { null }
    fun hush() { said = null }
    private fun say(d: JSONObject, text: String, undo: JSONObject? = null) { said = Said(text, undo); hush?.cancel(); hush = scope.launch { delay((d.getDouble("seconds") * 1000).toLong()); said = null } }

    private fun run(d: JSONObject) {
        when (Deed.valueOf(d.text("do"))) {
            Deed.request -> { val go: suspend () -> Unit = { answer(d.getLong("id"), Wire.send(d.text("method"), d.text("url"), Wire.headers(d.getJSONObject("headers")), if (d.text("method") == "GET") null else Wire.json(d.text("body")))) }; scope.launch { if (d.optBoolean("turn")) turn.withLock { go() } else go() } }
            Deed.listen -> { stream = d; if (seen || notify) listen() }
            Deed.hush -> { stream = null; live?.cancel(); live = null }
            Deed.keep -> keep(d.text("key"), d.opt("value"))
            Deed.say -> say(d, d.text("text"), d.optJSONObject("undo"))
            Deed.`open` -> try { app.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(d.text("url"))).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } catch (e: android.content.ActivityNotFoundException) { say(d, d.text("url")) }
            Deed.copy -> { app.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("", d.text("text"))); say(d, d.text("said")) }
            Deed.scan -> act?.scan()
            Deed.photo -> { photo = d; act?.choosePhoto() }
            Deed.file -> { file = d; val now = shared; shared = null; if (now != null) pdf(now) else act?.chooseFile() }
            Deed.alarm -> Timers.set(app, if (d.has("at")) d.getLong("at") else null, d.text("text"), d.optBoolean("sound"), d.text("kind"))
            Deed.ring -> { say(d, d.text("text")); if (seen) Timers.ring(app, d.optBoolean("sound")) }
            Deed.askNotify -> act?.askNotify()
            Deed.notify -> Timers.notify(app, Timers.LIST, d.text("kind"), d.text("title"), d.text("text"))
            Deed.speak -> asked.remove(d.getLong("to"))?.complete(json("ok" to d.getBoolean("ok"), "speech" to d.text("speech"), "final" to d.getBoolean("final")))
            Deed.leave -> act?.moveTaskToBack(true)
        }
    }
    private suspend fun answer(id: Long, r: Pair<Int, String>) = now("answer", json("id" to id, "status" to r.first, "body" to r.second))
    private fun keep(key: String, value: Any?) {
        if (key == "look") look = value as? JSONObject ?: JSONObject()
        if (key == "settings") notify = (value as? JSONObject)?.optBoolean("notify") == true
        scope.launch(thread) { val f = File(folder, "$key.json"); if (value == null || value == JSONObject.NULL) f.delete() else { val t = File(folder, "$key.new"); t.writeText(value.toString()); t.renameTo(f) } } // whole or not at all
    }
    private fun listen() { val d = stream ?: return; live?.cancel(); live = Wire.listen(scope, d.text("url"), Wire.headers(d.getJSONObject("headers")), Wire.headers(d.getJSONObject("pictures")), d.getJSONArray("tries").let { a -> List(a.length()) { a.getLong(it) } }) { topic, by -> withContext(Dispatchers.Main) { now("event", json("topic" to topic, "by" to by, "seen" to seen)) } } }

    private val asked = HashMap<Long, CompletableDeferred<JSONObject>>(); private var number = 0L
    /** A command by voice, with or without a screen. The core answers when the server has, and at the latest when it is told that the time is up. */
    suspend fun voice(command: String, captures: JSONObject): JSONObject {
        val to = ++number; val said = CompletableDeferred<JSONObject>().also { asked[to] = it }
        try { now("voice", json("to" to to, "command" to command, "captures" to captures)); withTimeoutOrNull(hello.getLong("patience")) { said.await() }?.let { return it }; now("late", json("to" to to)); return said.await() } finally { asked.remove(to) }
    }

    /** The picture somebody chose, made small enough to send; null: none. */
    fun photo(jpeg: ByteArray?) { val d = photo ?: return; photo = null; if (jpeg == null) return; scope.launch { answer(d.getLong("id"), Wire.send("POST", d.text("url"), Wire.headers(d.getJSONObject("headers")), Wire.picture(jpeg))) } }

    fun pdf(bytes: ByteArray?) { val d = file ?: return; file = null; if (bytes == null) return; scope.launch { answer(d.getLong("id"), Wire.send("POST", d.text("url"), Wire.headers(d.getJSONObject("headers")), Wire.pdf(bytes))) } }
    /** A PDF another app shared: it is what the next question for a file gets. */
    fun take(bytes: ByteArray) { shared = bytes; ask("act", json("act" to "bringFile")) }

    fun attach(a: MainActivity) { act = a }
    fun detach(a: MainActivity) { if (act === a) act = null }
    fun shown(on: Boolean) {
        val first = window == null; seen = on
        if (on) { if (live?.isActive != true) listen(); if (!first) ask("wake") } else if (!notify) { live?.cancel(); live = null }
    }
}
