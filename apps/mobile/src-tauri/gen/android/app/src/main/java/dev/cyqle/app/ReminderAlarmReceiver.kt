package dev.cyqle.app

import android.Manifest
import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat

/**
 * Fires 7-day offline fallback reminders and provides shared deterministic-ID deduplication
 * (Epic 5.5, spec §3.8). When an FCM data message arrives while online, calling
 * [cancelAndNotify] cancels the matching local alarm and posts under the exact same
 * deterministic notification ID so Android never displays a duplicate.
 */
class ReminderAlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.getIntExtra(EXTRA_ID, 0)
        if (id == 0) return
        val title = intent.getStringExtra(EXTRA_TITLE) ?: "Reminder"
        val body = intent.getStringExtra(EXTRA_BODY) ?: "You have a scheduled check-in."
        notifyNow(context, id, title, body)
    }

    companion object {
        const val CHANNEL_ID = "cyqle_reminders"
        const val EXTRA_ID = "notification_id"
        const val EXTRA_TITLE = "title"
        const val EXTRA_BODY = "body"

        fun ensureChannel(context: Context) {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
            val mgr = context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            if (mgr.getNotificationChannel(CHANNEL_ID) != null) return
            val channel = NotificationChannel(
                CHANNEL_ID,
                "Reminders",
                NotificationManager.IMPORTANCE_DEFAULT
            ).apply {
                description = "Cycle and daily reminders"
            }
            mgr.createNotificationChannel(channel)
        }

        fun alarmPendingIntent(
            context: Context,
            id: Int,
            title: String,
            body: String,
            flags: Int
        ): PendingIntent {
            val intent = Intent(context, ReminderAlarmReceiver::class.java).apply {
                action = "dev.cyqle.app.REMINDER_ALARM.$id"
                putExtra(EXTRA_ID, id)
                putExtra(EXTRA_TITLE, title)
                putExtra(EXTRA_BODY, body)
            }
            return PendingIntent.getBroadcast(
                context,
                id,
                intent,
                flags or PendingIntent.FLAG_IMMUTABLE
            )
        }

        fun cancelAlarm(context: Context, id: Int) {
            val intent = Intent(context, ReminderAlarmReceiver::class.java).apply {
                action = "dev.cyqle.app.REMINDER_ALARM.$id"
            }
            val pi = PendingIntent.getBroadcast(
                context,
                id,
                intent,
                PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE
            ) ?: return
            val am = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
            am.cancel(pi)
            pi.cancel()
        }

        /** Dedupe entry point for FCM data messages: cancel local alarm, then post once. */
        fun cancelAndNotify(context: Context, id: Int, title: String, body: String) {
            cancelAlarm(context, id)
            notifyNow(context, id, title, body)
        }

        fun notifyNow(context: Context, id: Int, title: String, body: String) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                ContextCompat.checkSelfPermission(context, Manifest.permission.POST_NOTIFICATIONS) !=
                PackageManager.PERMISSION_GRANTED
            ) {
                return
            }
            ensureChannel(context)
            val launch = context.packageManager.getLaunchIntentForPackage(context.packageName)
            val tapIntent = launch?.let {
                PendingIntent.getActivity(
                    context,
                    id,
                    it,
                    PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
                )
            }
            val notif = NotificationCompat.Builder(context, CHANNEL_ID)
                .setSmallIcon(R.mipmap.ic_launcher)
                .setContentTitle(title)
                .setContentText(body)
                .setAutoCancel(true)
                .setPriority(NotificationCompat.PRIORITY_DEFAULT)
                .apply { if (tapIntent != null) setContentIntent(tapIntent) }
                .build()
            NotificationManagerCompat.from(context).notify(id, notif)
        }
    }
}
