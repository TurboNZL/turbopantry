package app.turbopantry

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.AudioManager
import android.media.RingtoneManager
import android.media.ToneGenerator
import android.os.Handler
import android.os.Looper
import android.os.VibrationEffect
import android.os.Vibrator

/** A timer that is done: heard and felt in the app, a notification when it is not open. */
object Timers {
    const val LOUD = "timer"; const val QUIET = "timer-quiet"; const val LIST = "list"
    private val BUZZ = longArrayOf(0, 300, 150, 300, 150, 300)
    private fun intent(c: Context, text: String, sound: Boolean, kind: String) = PendingIntent.getBroadcast(c, 1, Intent(c, TimerReceiver::class.java).putExtra("text", text).putExtra("sound", sound).putExtra("kind", kind), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    fun set(c: Context, at: Long?, text: String, sound: Boolean, kind: String) {
        val m = c.getSystemService(AlarmManager::class.java); val i = intent(c, text, sound, kind)
        if (at == null) m.cancel(i) else try { m.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, i) } catch (e: SecurityException) { m.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, i) }
    }
    fun ring(c: Context, sound: Boolean) {
        c.getSystemService(Vibrator::class.java).vibrate(VibrationEffect.createWaveform(BUZZ, -1)); if (!sound) return
        val t = try { ToneGenerator(AudioManager.STREAM_ALARM, 80) } catch (e: RuntimeException) { return }
        val h = Handler(Looper.getMainLooper()); for (i in 0 until 4) h.postDelayed({ t.startTone(ToneGenerator.TONE_PROP_BEEP2, 250) }, i * 450L); h.postDelayed({ t.release() }, 2500)
    }
    /** `kind`: what the phone's own settings call this sort of notification. */
    fun notify(c: Context, channel: String, kind: String, title: String, text: String) {
        val m = c.getSystemService(NotificationManager::class.java); if (!m.areNotificationsEnabled()) return
        if (m.getNotificationChannel(channel) == null) m.createNotificationChannel(NotificationChannel(channel, kind, if (channel == LIST) NotificationManager.IMPORTANCE_DEFAULT else NotificationManager.IMPORTANCE_HIGH).apply {
            if (channel != LIST) { enableVibration(true); vibrationPattern = BUZZ; setSound(if (channel == LOUD) RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM) else null, AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).build()) }
        })
        val open = PendingIntent.getActivity(c, 2, Intent(c, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE)
        m.notify(channel.hashCode(), Notification.Builder(c, channel).setSmallIcon(R.drawable.ic_stat_app).setContentTitle(title).setContentText(text).setContentIntent(open).setAutoCancel(true).build())
    }
}
class TimerReceiver : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { if (!MainActivity.seen) Timers.notify(c, if (i.getBooleanExtra("sound", true)) Timers.LOUD else Timers.QUIET, i.getStringExtra("kind").orEmpty(), i.getStringExtra("text").orEmpty(), "") } }
