package dev.joaodforce.alembrei

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import androidx.core.content.edit
import uniffi.alembrei_core.PlannedAlert
import uniffi.alembrei_core.Strength

/** Makes the system's alarms match the plan that Rust returns. */
object AlertScheduler {
    /** Android refuses more than 500 alarms per app. */
    private const val LIMIT = 200u
    private const val SCHEDULED = "scheduled"

    @Synchronized
    fun sync(context: Context) {
        val alarms = context.getSystemService(AlarmManager::class.java)
        val saved = context.createDeviceProtectedStorageContext()
            .getSharedPreferences("alerts", Context.MODE_PRIVATE)
        val plan = context.engine.plan(System.currentTimeMillis(), LIMIT)
        val wanted = plan.map { it.id }.toSet()

        saved.getStringSet(SCHEDULED, emptySet()).orEmpty()
            .filterNot { it in wanted }
            .forEach { alarms.cancel(alertIntent(context, it, null)) }
        // Saved first: if the app is stopped halfway, the next sync can still cancel these.
        saved.edit(commit = true) { putStringSet(SCHEDULED, wanted) }
        plan.forEach { schedule(context, alarms, it) }
    }

    fun canBeExact(context: Context): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.S ||
            context.getSystemService(AlarmManager::class.java).canScheduleExactAlarms()

    private fun schedule(context: Context, alarms: AlarmManager, alert: PlannedAlert) {
        val intent = alertIntent(context, alert.id, alert)
        when {
            !canBeExact(context) ->
                alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, alert.fireAtMs, intent)
            alert.strength == Strength.CRITICAL -> {
                val show = PendingIntent.getActivity(
                    context,
                    0,
                    Intent(context, MainActivity::class.java),
                    PendingIntent.FLAG_IMMUTABLE,
                )
                alarms.setAlarmClock(AlarmManager.AlarmClockInfo(alert.fireAtMs, show), intent)
            }
            // Android spaces these out while the device is idle, to roughly one every 9 minutes.
            else ->
                alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, alert.fireAtMs, intent)
        }
    }

    /** The alert id is in the data, so each alert gets an alarm of its own. */
    private fun alertIntent(context: Context, id: String, alert: PlannedAlert?): PendingIntent {
        val intent = Intent(context, AlertReceiver::class.java)
            .setData(Uri.fromParts("alembrei", id, null))
        if (alert != null) {
            intent.putExtra(AlertReceiver.TITLE, alert.title)
                .putExtra(AlertReceiver.REMINDER, alert.reminderId.toInt())
                .putExtra(AlertReceiver.CRITICAL, alert.strength == Strength.CRITICAL)
        }
        return PendingIntent.getBroadcast(
            context,
            0,
            intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
    }
}
