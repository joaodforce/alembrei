package dev.joaodforce.alembrei

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import java.util.TimeZone

/** Runs when an alert is due. */
class AlertReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.data?.schemeSpecificPart ?: return
        AlertNotifier.show(
            context,
            alertId = id,
            reminderId = intent.getIntExtra(REMINDER, 0),
            title = intent.getStringExtra(TITLE).orEmpty(),
            critical = intent.getBooleanExtra(CRITICAL, false),
        )
        context.engine.delivered(id, System.currentTimeMillis())
        AlertScheduler.sync(context)
    }

    companion object {
        const val TITLE = "title"
        const val REMINDER = "reminder"
        const val CRITICAL = "critical"
    }
}

/** Runs when the person taps Done or Snooze. */
class AnswerReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.data?.schemeSpecificPart ?: return
        answer(context, id, intent.getIntExtra(AlertReceiver.REMINDER, 0), intent.action == SNOOZE)
    }

    companion object {
        const val DONE = "dev.joaodforce.alembrei.DONE"
        const val SNOOZE = "dev.joaodforce.alembrei.SNOOZE"
        private const val SNOOZE_MINUTES = 10u

        fun answer(context: Context, alertId: String, reminderId: Int, snooze: Boolean) {
            if (snooze) {
                context.engine.snooze(alertId, SNOOZE_MINUTES, System.currentTimeMillis())
            } else {
                context.engine.done(alertId)
            }
            AlertNotifier.clear(context, reminderId)
            AlertScheduler.sync(context)
        }
    }
}

/** Android forgets alarms on restart, and times move when the clock or zone changes. */
class SystemReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        context.engine.setTimeZone(TimeZone.getDefault().id)
        AlertScheduler.sync(context)
    }
}
