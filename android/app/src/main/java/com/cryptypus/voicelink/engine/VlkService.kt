package com.cryptypus.voicelink.engine

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Color
import android.graphics.drawable.Icon
import android.os.Build
import android.os.IBinder
import android.text.SpannableString
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import com.cryptypus.voicelink.MainActivity
import com.cryptypus.voicelink.R
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Foreground Service (`microphone|mediaProjection` types) with a public phone-app-style
 * notification exposing live chronometer, Mute/Unmute, Speaker/Earpiece, and Disconnect actions.
 */
class VlkService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        instance = this
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_MUTE -> {
                controls?.onToggleMute() ?: stopSelf()
                return START_NOT_STICKY
            }
            ACTION_SPEAKER -> {
                controls?.onToggleSpeaker()
                return START_NOT_STICKY
            }
            ACTION_DISCONNECT -> {
                controls?.onDisconnect()
                stopSelf()
                return START_NOT_STICKY
            }
        }
        // System restart with no live session to resume.
        if (intent == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        text = intent.getStringExtra("label") ?: text
        val withProjection = intent.getBooleanExtra("projection", false)
        val wantProjection = withProjection || projectionFgActive.get()
        val notification = buildNotification()

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val fgType = if (wantProjection) {
                ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE or ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION
            } else {
                ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE
            }
            try {
                startForeground(NOTIFICATION_ID, notification, fgType)
                if (wantProjection) {
                    projectionFgActive.set(true)
                    projectionLatch?.countDown()
                }
            } catch (_: Exception) {
                try {
                    startForeground(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
                } catch (_: Exception) {}
                projectionFgActive.set(false)
                if (withProjection) projectionLatch?.countDown()
            }
        } else {
            startForeground(NOTIFICATION_ID, notification)
            if (withProjection) {
                projectionFgActive.set(true)
                projectionLatch?.countDown()
            }
        }
        return START_NOT_STICKY
    }

    private fun buildNotification(): Notification {
        val channelId = "voicelink_call_public"
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
            if (nm.getNotificationChannel(channelId) == null) {
                nm.createNotificationChannel(
                    NotificationChannel(
                        channelId,
                        "VoiceLink Active Calls & Streams",
                        NotificationManager.IMPORTANCE_LOW
                    ).apply {
                        description = "Ongoing encrypted call and stream controls visible on lock screen"
                        lockscreenVisibility = Notification.VISIBILITY_PUBLIC
                        setShowBadge(false)
                        enableVibration(false)
                        setSound(null, null)
                    }
                )
            }
        }
        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(this, channelId)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(this).setPriority(Notification.PRIORITY_LOW)
        }
        val smallIcon = R.drawable.ic_stat_voicelink
        val openIntent = Intent(this, MainActivity::class.java)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
        val piFlags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE

        fun action(label: CharSequence, iconRes: Int, name: String, code: Int): Notification.Action {
            val pi = PendingIntent.getService(
                this,
                code,
                Intent(this, VlkService::class.java).setAction(name),
                piFlags
            )
            return Notification.Action.Builder(
                Icon.createWithResource(this, iconRes),
                label,
                pi
            ).build()
        }

        val disconnectLabel = SpannableString("Disconnect").apply {
            setSpan(ForegroundColorSpan(Color.parseColor("#F07C8C")), 0, length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }

        builder
            .setContentTitle(title)
            .setContentText(text)
            .setSmallIcon(smallIcon)
            .setColor(0xFF9BA5FF.toInt())
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setCategory(Notification.CATEGORY_CALL)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setContentIntent(PendingIntent.getActivity(this, 0, openIntent, piFlags))
            .addAction(
                action(
                    if (muted) "Unmute" else "Mute",
                    if (muted) R.drawable.ic_notif_mic_off else R.drawable.ic_notif_mic,
                    ACTION_MUTE,
                    1
                )
            )
            .addAction(
                action(
                    if (speakerOn) "Earpiece" else "Speaker",
                    if (speakerOn) R.drawable.ic_notif_earpiece else R.drawable.ic_notif_speaker,
                    ACTION_SPEAKER,
                    2
                )
            )
            .addAction(action(disconnectLabel, R.drawable.ic_notif_hangup, ACTION_DISCONNECT, 3))

        if (connectedSinceMs > 0L) {
            builder.setShowWhen(true)
            builder.setUsesChronometer(true)
            builder.setWhen(connectedSinceMs)
        } else {
            builder.setShowWhen(false)
            builder.setUsesChronometer(false)
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            builder.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
        }
        return builder.build()
    }

    override fun onDestroy() {
        projectionFgActive.set(false)
        instance = null
        super.onDestroy()
    }

    /** Implemented by MainActivity; cleared when destroyed. */
    interface Controls {
        fun onToggleMute()
        fun onToggleSpeaker()
        fun onDisconnect()
    }

    companion object {
        private const val NOTIFICATION_ID = 48000
        private const val ACTION_MUTE = "com.cryptypus.voicelink.action.MUTE"
        private const val ACTION_SPEAKER = "com.cryptypus.voicelink.action.SPEAKER"
        private const val ACTION_DISCONNECT = "com.cryptypus.voicelink.action.DISCONNECT"
        private val projectionFgActive = AtomicBoolean(false)
        @Volatile private var projectionLatch: CountDownLatch? = null
        @Volatile private var instance: VlkService? = null
        @Volatile private var title = "VoiceLink"
        @Volatile private var text = "Encrypted audio active"
        @Volatile private var muted = false
        @Volatile private var speakerOn = true
        @Volatile private var connectedSinceMs = 0L
        @Volatile var controls: Controls? = null

        /** Main thread only. Re-posts notification only when visible fields change. */
        fun update(
            newTitle: String,
            newText: String,
            newMuted: Boolean,
            newSpeakerOn: Boolean,
            newConnectedSinceMs: Long = 0L
        ) {
            if (newTitle == title && newText == text && newMuted == muted &&
                newSpeakerOn == speakerOn && newConnectedSinceMs == connectedSinceMs
            ) return
            title = newTitle
            text = newText
            muted = newMuted
            speakerOn = newSpeakerOn
            connectedSinceMs = newConnectedSinceMs
            val s = instance ?: return
            try {
                (s.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager)
                    .notify(NOTIFICATION_ID, s.buildNotification())
            } catch (_: Exception) {}
        }

        fun start(context: Context, label: String, withProjection: Boolean = false) {
            if (withProjection && !projectionFgActive.get()) {
                projectionLatch = CountDownLatch(1)
            }
            text = label
            val intent = Intent(context, VlkService::class.java)
                .putExtra("label", label)
                .putExtra("projection", withProjection)
            try {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    context.startForegroundService(intent)
                } else {
                    context.startService(intent)
                }
            } catch (_: Exception) {
                if (withProjection) projectionLatch?.countDown()
            }
        }

        fun awaitProjectionForeground(timeoutMs: Long = 1500L): Boolean {
            if (projectionFgActive.get()) return true
            val latch = projectionLatch ?: return false
            return try {
                latch.await(timeoutMs, TimeUnit.MILLISECONDS) && projectionFgActive.get()
            } catch (_: InterruptedException) {
                false
            }
        }

        fun stop(context: Context) {
            projectionFgActive.set(false)
            connectedSinceMs = 0L
            try { context.stopService(Intent(context, VlkService::class.java)) } catch (_: Exception) {}
        }
    }
}
