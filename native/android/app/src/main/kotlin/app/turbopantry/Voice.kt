package app.turbopantry

import android.app.Service
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.os.Message
import android.os.Messenger
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.json.JSONObject
import java.security.MessageDigest

/**
 * Voice commands for TurboSuite (its docs/HOOKS.md; the engine's droid-auto-hook module): 1 asks which commands there are, 2 runs one. This only carries them to the
 * core and back. The service is open to every app on the phone, so each message is checked by itself: TurboSuite's package name AND the certificate it is signed with.
 */
class Voice : Service() {
    private val thread = HandlerThread("voice").apply { start() }
    private val messenger by lazy { Messenger(object : Handler(thread.looper) { override fun handleMessage(m: Message) = heard(m) }) }
    override fun onBind(i: Intent?): IBinder = messenger.binder
    override fun onDestroy() { thread.quitSafely(); super.onDestroy() }

    private fun heard(m: Message) {
        val from = m.replyTo ?: return
        val out = try { if (!trusted(m.sendingUid)) no("Not allowed") else when (m.what) { 1 -> Rust.core("commands", "{}"); 2 -> run(JSONObject(m.data.getString("json") ?: "{}")); else -> "{}" } } catch (e: Exception) { no("Something went wrong in TurboPantry") }
        try { from.send(Message.obtain(null, m.what).apply { data = Bundle().apply { putString("json", out) } }) } catch (e: android.os.RemoteException) { /* it is gone */ }
    }
    private fun run(q: JSONObject): String = runBlocking { withTimeout(5500) { (application as PantryApp).answer(q.text("command"), q.optJSONObject("captures") ?: JSONObject()) } }.toString()
    private fun no(why: String) = json("ok" to false, "speech" to why, "final" to true).toString()

    private fun trusted(uid: Int): Boolean = try {
        packageManager.getPackagesForUid(uid).orEmpty().contains(SUITE) && packageManager.getPackageInfo(SUITE, PackageManager.GET_SIGNING_CERTIFICATES).signingInfo?.apkContentsSigners.orEmpty().any { s -> MessageDigest.getInstance("SHA-256").digest(s.toByteArray()).joinToString("") { "%02x".format(it) } == KEY }
    } catch (e: PackageManager.NameNotFoundException) { false }

    private companion object { const val SUITE = "turbonzl.turbodroidauto.android"; const val KEY = "5039379be5058a5ed1c1299b79ecf2304efda0e1fe75e8e62d91d656f5a11364" }
}
