package dev.joaodforce.alembrei

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.RingtoneManager
import android.net.Uri
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat

/** Shows alerts, and the buttons to answer them. */
object AlertNotifier {
    private const val NORMAL = "normal"
    private const val CRITICAL = "critical"

    // Without permission the system drops the notification; the main screen asks for it.
    @SuppressLint("MissingPermission")
    fun show(
        context: Context,
        alertId: String,
        reminderId: Int,
        title: String,
        critical: Boolean,
    ) {
        createChannels(context)
        val texts = context.texts
        val builder = NotificationCompat.Builder(context, if (critical) CRITICAL else NORMAL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(title)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setCategory(
                if (critical) NotificationCompat.CATEGORY_ALARM
                else NotificationCompat.CATEGORY_REMINDER,
            )
            .setContentIntent(
                PendingIntent.getActivity(
                    context,
                    0,
                    Intent(context, MainActivity::class.java),
                    PendingIntent.FLAG_IMMUTABLE,
                ),
            )
            .addAction(0, texts.done, answerIntent(context, AnswerReceiver.DONE, alertId, reminderId))
            .addAction(
                0,
                texts.snooze,
                answerIntent(context, AnswerReceiver.SNOOZE, alertId, reminderId),
            )
        if (critical) {
            builder.setFullScreenIntent(alarmScreen(context, alertId, reminderId, title), true)
        }
        val notification = builder.build()
        if (critical) {
            // Keeps ringing until the person answers.
            notification.flags = notification.flags or Notification.FLAG_INSISTENT
        }
        // One notification per reminder, so a repeat replaces the one before it.
        NotificationManagerCompat.from(context).notify(reminderId, notification)
    }

    fun clear(context: Context, reminderId: Int) {
        NotificationManagerCompat.from(context).cancel(reminderId)
    }

    fun canShow(context: Context): Boolean {
        val manager = context.getSystemService(NotificationManager::class.java)
        return manager.areNotificationsEnabled() && canFillScreen(context)
    }

    fun canFillScreen(context: Context): Boolean =
        Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE ||
            context.getSystemService(NotificationManager::class.java).canUseFullScreenIntent()

    /** Creating a channel again only updates its name, which follows the phone's language. */
    private fun createChannels(context: Context) {
        val texts = context.texts
        val high = NotificationManager.IMPORTANCE_HIGH
        val normal = NotificationChannel(NORMAL, texts.channelNormal, high)
        val critical = NotificationChannel(CRITICAL, texts.channelCritical, high).apply {
            setSound(
                RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM),
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_ALARM)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                    .build(),
            )
            enableVibration(true)
        }
        context.getSystemService(NotificationManager::class.java)
            .createNotificationChannels(listOf(normal, critical))
    }

    private fun answerIntent(
        context: Context,
        action: String,
        alertId: String,
        reminderId: Int,
    ): PendingIntent = PendingIntent.getBroadcast(
        context,
        0,
        Intent(context, AnswerReceiver::class.java)
            .setAction(action)
            .setData(Uri.fromParts("alembrei", alertId, null))
            .putExtra(AlertReceiver.REMINDER, reminderId),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )

    private fun alarmScreen(
        context: Context,
        alertId: String,
        reminderId: Int,
        title: String,
    ): PendingIntent = PendingIntent.getActivity(
        context,
        0,
        Intent(context, AlarmActivity::class.java)
            .setData(Uri.fromParts("alembrei", alertId, null))
            .putExtra(AlertReceiver.REMINDER, reminderId)
            .putExtra(AlertReceiver.TITLE, title),
        PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
    )
}
