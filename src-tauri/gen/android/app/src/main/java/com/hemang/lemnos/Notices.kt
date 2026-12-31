package com.hemang.lemnos

import android.Manifest
import android.app.Activity
import android.app.ActivityManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.util.Log
import androidx.core.app.ActivityCompat
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.content.ContextCompat
import java.io.File
import java.lang.ref.WeakReference

/**
 * Android's side of notices. Rust decides what to tell and when to listen; this shows it, asks
 * for permission and runs [NoticeService]. Every call is safe without the library.
 */
object Notices {
  const val ASK = 7001
  private const val CHATS = "chats"
  private const val LISTENING = "listening"
  private const val OPEN = "com.hemang.lemnos.OPEN_CHAT"
  private const val CHAT = "chat"
  private const val STORE = "notices"

  private lateinit var app: Context
  private var activity = WeakReference<Activity>(null)

  private external fun nativeAttach()
  private external fun nativeListen(dataDir: String, key: ByteArray, name: String)
  private external fun nativeOpened(chat: String)
  private external fun nativeAnswered()

  private val store get() = app.getSharedPreferences(STORE, Context.MODE_PRIVATE)

  /** Called by the activity and by the service, whichever starts the process. */
  @Synchronized
  fun attach(context: Context) {
    app = context.applicationContext
    if (context is Activity) activity = WeakReference(context)
    if (LinkBridge.loaded) nativeAttach()
  }

  /** Starts the link from the service, which may be all there is of Lemnos. */
  fun listen() {
    if (!LinkBridge.loaded) return
    val key = try {
      DataKey(File(app.filesDir, "link-data.key"), KeystoreWrapper()).load()
    } catch (e: Exception) {
      Log.w("Lemnos", "The phone's key store could not be used.")
      return
    }
    nativeListen(app.dataDir.absolutePath, key, DeviceName.read(app))
  }

  /** Hands the chat of a tapped notice to Rust, once. */
  fun opened(intent: Intent) {
    if (intent.action != OPEN) return
    val chat = intent.getStringExtra(CHAT) ?: return
    intent.removeExtra(CHAT)
    if (LinkBridge.loaded) nativeOpened(chat)
  }

  fun answered() {
    if (LinkBridge.loaded) nativeAnswered()
  }

  /** `granted`, `denied`, or `prompt` while Android has not been asked. */
  fun permission(): String {
    channels()
    val shown = NotificationManagerCompat.from(app)
    val blocked = Build.VERSION.SDK_INT >= Build.VERSION_CODES.O &&
      shown.getNotificationChannel(CHATS)?.importance == NotificationManager.IMPORTANCE_NONE
    return Permission.of(
      enabled = shown.areNotificationsEnabled() && !blocked,
      sdk = Build.VERSION.SDK_INT,
      asked = store.getBoolean("asked", false)
    )
  }

  /** Whether the person has restricted what Lemnos may do in the background. */
  fun restricted(): Boolean =
    Build.VERSION.SDK_INT >= Build.VERSION_CODES.P &&
      app.getSystemService(ActivityManager::class.java).isBackgroundRestricted

  fun ask() {
    val front = activity.get() ?: return
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
    store.edit().putBoolean("asked", true).apply()
    front.runOnUiThread {
      ActivityCompat.requestPermissions(front, arrayOf(Manifest.permission.POST_NOTIFICATIONS), ASK)
    }
  }

  /** Whether the service was last wanted, for a phone that has just started again. */
  fun wanted(context: Context): Boolean =
    context.getSharedPreferences(STORE, Context.MODE_PRIVATE).getBoolean("listen", false)

  /** Android lets the service be started only from the front; it can be stopped at any time. */
  fun keep(on: Boolean, front: Boolean) {
    store.edit().putBoolean("listen", on).apply()
    val service = Intent(app, NoticeService::class.java)
    if (!on) {
      app.stopService(service)
    } else if (front && !NoticeService.running) {
      start(app)
    }
  }

  fun start(context: Context) {
    try {
      ContextCompat.startForegroundService(context, Intent(context, NoticeService::class.java))
    } catch (e: RuntimeException) {
      Log.w("Lemnos", "Android did not let Lemnos listen for notices: ${e.javaClass.simpleName}")
    }
  }

  /** A short hold on the processor, so that what was just heard is dealt with. */
  fun awake() {
    app.getSystemService(PowerManager::class.java)
      .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "lemnos:notices")
      .apply { setReferenceCounted(false) }
      .acquire(10_000)
  }

  private fun channels() {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
    val manager = app.getSystemService(NotificationManager::class.java)
    manager.createNotificationChannel(
      NotificationChannel(CHATS, "Chats", NotificationManager.IMPORTANCE_DEFAULT)
    )
    manager.createNotificationChannel(
      NotificationChannel(LISTENING, "Listening for your Mac", NotificationManager.IMPORTANCE_LOW)
    )
  }

  private fun open(context: Context, chat: String?): PendingIntent {
    val intent = Intent(context, MainActivity::class.java)
      .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
    if (chat != null) {
      // The data tells the intents of different chats apart.
      intent.setAction(OPEN).setData(Uri.fromParts("lemnos-chat", chat, null)).putExtra(CHAT, chat)
    }
    return PendingIntent.getActivity(
      context, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
    )
  }

  /**
   * One notice for each chat: a newer one takes the older one's place. An empty chat is a notice
   * of several, which opens Lemnos.
   */
  fun post(chat: String, title: String, words: String) {
    channels()
    val notice = NotificationCompat.Builder(app, CHATS)
      .setSmallIcon(R.drawable.ic_notice)
      .setContentTitle(title)
      .setContentText(words)
      .setStyle(NotificationCompat.BigTextStyle().bigText(words))
      .setCategory(NotificationCompat.CATEGORY_STATUS)
      .setContentIntent(open(app, chat.ifEmpty { null }))
      .setAutoCancel(true)
      .build()
    try {
      NotificationManagerCompat.from(app).notify(chat, 1, notice)
    } catch (e: SecurityException) {
      // Permission was taken away a moment ago.
    }
  }

  /** What Android requires a listening service to show. */
  fun listening(context: Context): Notification {
    channels()
    return NotificationCompat.Builder(context, LISTENING)
      .setSmallIcon(R.drawable.ic_notice)
      .setContentTitle("Listening for your Mac")
      .setContentIntent(open(context, null))
      .setOngoing(true)
      .setShowWhen(false)
      .build()
  }
}
