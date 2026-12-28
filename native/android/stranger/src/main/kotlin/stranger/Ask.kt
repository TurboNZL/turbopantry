package stranger

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.util.Log

/** Asks which commands there are, and tries one that would change the list. What comes back goes to the log. */
class Ask : Activity(), ServiceConnection {
    private val answers = Messenger(object : Handler(Looper.getMainLooper()) { override fun handleMessage(m: Message) { Log.i("Stranger", "answer ${m.what}: ${m.data.getString("json")}") } })
    override fun onCreate(saved: Bundle?) { super.onCreate(saved); Log.i("Stranger", "bound: ${bindService(Intent("turbonzl.droidauto.HOOK").setPackage("turbonzl.turbopantry.android"), this, Context.BIND_AUTO_CREATE)}") }
    override fun onServiceConnected(n: ComponentName?, b: IBinder?) { val m = Messenger(b); for ((what, json) in listOf(1 to "{\"v\":1}", 2 to "{\"v\":1,\"command\":\"add_item\",\"captures\":{\"item\":\"poison\"}}")) m.send(Message.obtain(null, what).apply { data = Bundle().apply { putString("json", json) }; replyTo = answers }) }
    override fun onServiceDisconnected(n: ComponentName?) { Log.i("Stranger", "gone") }
    override fun onDestroy() { unbindService(this); super.onDestroy() }
}
