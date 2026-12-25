package dev.cyqle.app

import android.Manifest
import android.app.Activity
import android.app.AlarmManager
import android.app.PendingIntent
import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.content.ContextCompat
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class PartnerReminderArgs {
    var enabled: Boolean? = null
}

@InvokeArg
class ScheduledEventArg {
    var id: Int = 0
    var triggerAtMs: Long = 0L
    var title: String = "Reminder"
    var body: String = "You have a scheduled check-in."
}

@InvokeArg
class SyncScheduleArgs {
    var events: List<ScheduledEventArg> = emptyList()
}

/**
 * Local 7-day fallback alarm scheduling, Android 13+ notification permission, and reflection-safe
 * FCM token lookup (Epics 5.3, 5.5, 5.6, gate G2).
 */
@TauriPlugin(
    permissions = [
        Permission(strings = [Manifest.permission.POST_NOTIFICATIONS], alias = "notifications")
    ]
)
class NotificationsPlugin(private val activity: Activity) : Plugin(activity) {
    private val prefs = activity.getSharedPreferences("cyqle_notifications", Context.MODE_PRIVATE)

    @Command
    fun permissionStatus(invoke: Invoke) {
        val granted = isGranted()
        invoke.resolve(JSObject().apply {
            put("granted", granted)
        })
    }

    @Command
    fun requestPermission(invoke: Invoke) {
        if (isGranted()) {
            invoke.resolve(JSObject().apply { put("granted", true) })
            return
        }
        requestPermissionForAlias("notifications", invoke, "onPermissionResult")
    }

    @PermissionCallback
    fun onPermissionResult(invoke: Invoke) {
        invoke.resolve(JSObject().apply { put("granted", isGranted()) })
    }

    // Independent of the personal cycle schedule. No health data in the alarm.
    @Command
    fun partnerReminder(invoke: Invoke) {
        val enabled = invoke.parseArgs(PartnerReminderArgs::class.java).enabled
        val id = 2147483646
        val key = "partner_check_in"
        var time = prefs.getLong(key, 0L)
        if (enabled != null) {
            ReminderAlarmReceiver.cancelAlarm(activity, id)
            time = 0
            if (enabled && isGranted()) {
                time = java.util.Calendar.getInstance().apply {
                    add(java.util.Calendar.DAY_OF_YEAR, 1)
                    set(java.util.Calendar.HOUR_OF_DAY, 9)
                    set(java.util.Calendar.MINUTE, 0)
                    set(java.util.Calendar.SECOND, 0)
                    set(java.util.Calendar.MILLISECOND, 0)
                }.timeInMillis
                ReminderAlarmReceiver.ensureChannel(activity)
                val alarm = ReminderAlarmReceiver.alarmPendingIntent(
                    activity, id, "Reminder", "You have a scheduled check-in.",
                    PendingIntent.FLAG_UPDATE_CURRENT
                )
                val manager = activity.getSystemService(Context.ALARM_SERVICE) as AlarmManager
                manager.set(AlarmManager.RTC_WAKEUP, time, alarm)
            }
            prefs.edit().putLong(key, time).apply()
        }
        invoke.resolve(JSObject().apply { put("time", if (isGranted()) time else 0L) })
    }

    @Command
    fun syncSchedule(invoke: Invoke) {
        val args = invoke.parseArgs(SyncScheduleArgs::class.java)
        val am = activity.getSystemService(Context.ALARM_SERVICE) as AlarmManager
        val prevIds = prefs.getStringSet(KEY_ACTIVE_IDS, emptySet()).orEmpty()
        for (raw in prevIds) {
            raw.toIntOrNull()?.let { ReminderAlarmReceiver.cancelAlarm(activity, it) }
        }

        val nowMs = System.currentTimeMillis()
        val nextIds = mutableSetOf<String>()
        ReminderAlarmReceiver.ensureChannel(activity)
        for (ev in args.events) {
            if (ev.id <= 0 || ev.triggerAtMs <= nowMs) continue
            val pi = ReminderAlarmReceiver.alarmPendingIntent(
                activity,
                ev.id,
                ev.title,
                ev.body,
                PendingIntent.FLAG_UPDATE_CURRENT
            )
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, ev.triggerAtMs, pi)
            } else {
                am.set(AlarmManager.RTC_WAKEUP, ev.triggerAtMs, pi)
            }
            nextIds.add(ev.id.toString())
        }
        prefs.edit().putStringSet(KEY_ACTIVE_IDS, nextIds).apply()
        invoke.resolve(JSObject().apply { put("scheduled", nextIds.size) })
    }

    /**
     * Reads the FCM registration token when Firebase Messaging is configured in the build,
     * returning `null` cleanly while Firebase credentials are not yet provisioned.
     */
    @Command
    fun fcmToken(invoke: Invoke) {
        try {
            val cls = Class.forName("com.google.firebase.messaging.FirebaseMessaging")
            val instance = cls.getMethod("getInstance").invoke(null)
            val task = cls.getMethod("getToken").invoke(instance)
            val taskCls = Class.forName("com.google.android.gms.tasks.Task")
            val completeListener = Class.forName("com.google.android.gms.tasks.OnCompleteListener")
            val proxy = java.lang.reflect.Proxy.newProxyInstance(
                completeListener.classLoader,
                arrayOf(completeListener)
            ) { _, _, methodArgs ->
                val done = methodArgs?.firstOrNull()
                val ok = done != null && (taskCls.getMethod("isSuccessful").invoke(done) as? Boolean == true)
                val token = if (ok) taskCls.getMethod("getResult").invoke(done) as? String else null
                invoke.resolve(JSObject().apply { put("token", token) })
                null
            }
            taskCls.getMethod("addOnCompleteListener", completeListener).invoke(task, proxy)
        } catch (_: Throwable) {
            invoke.resolve(JSObject().apply { put("token", null as String?) })
        }
    }

    private fun isGranted(): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return true
        return ContextCompat.checkSelfPermission(
            activity,
            Manifest.permission.POST_NOTIFICATIONS
        ) == PackageManager.PERMISSION_GRANTED
    }

    private companion object {
        const val KEY_ACTIVE_IDS = "active_alarm_ids"
    }
}
