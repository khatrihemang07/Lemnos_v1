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
  private const val MAC = "mac"
  private const val STORE = "notices"
  private const val GROUP = "com.hemang.lemnos.CHATS"
  private const val OVER = 2
  /** Past this many, Android would refuse new ones: the oldest give way and are counted. */
  private const val MOST = 40
  private const val PAUSED_FOR = "pausedFor"
  private const val PAUSED_AT = "pausedAt"
  private const val RECENT = 3 * 24 * 60 * 60 * 1000L

  private var awakeWhileWorking: PowerManager.WakeLock? = null
  /** Whether a chat is at work on the Mac, as last heard. */
  @Volatile var busy = false
    private set
  /** The last gap in the service's ticking, as (from, to) by the wall clock. */
  private var gap: Pair<Long, Long>? = null

  private lateinit var app: Context
  private var activity = WeakReference<Activity>(null)

  private external fun nativeAttach()
  private external fun nativeListen(dataDir: String, key: ByteArray, name: String)
  private external fun nativeOpened(chat: String, mac: String)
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
    // The tap has taken its notice down.
    summarise(null, chat)
    if (LinkBridge.loaded) nativeOpened(chat, intent.getStringExtra(MAC).orEmpty())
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
      NotificationChannel(CHATS, "Chats", NotificationManager.IMPORTANCE_DEFAULT).apply {
        lockscreenVisibility = Notification.VISIBILITY_PRIVATE
      }
    )
    manager.createNotificationChannel(
      NotificationChannel(LISTENING, "Listening for your Mac", NotificationManager.IMPORTANCE_LOW)
    )
  }

  private fun open(context: Context, chat: String?, mac: String = ""): PendingIntent {
    val intent = Intent(context, MainActivity::class.java)
      .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
    if (chat != null) {
      // The data tells the intents of different chats apart.
      intent.setAction(OPEN).setData(Uri.fromParts("lemnos-chat", chat, mac))
        .putExtra(CHAT, chat).putExtra(MAC, mac)
    }
    return PendingIntent.getActivity(
      context, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
    )
  }

  /**
   * One notice for each chat, under one group: a chat's newer one takes only its own older one's
   * place, so what has not been seen stays. A locked screen shows [public] alone: a title is the
   * start of what was asked.
   */
  fun post(chat: String, title: String, words: String, public: String, mac: String) {
    channels()
    val locked = NotificationCompat.Builder(app, CHATS)
      .setSmallIcon(R.drawable.ic_notice)
      .setContentTitle(public)
      .setCategory(NotificationCompat.CATEGORY_STATUS)
      .build()
    val notice = NotificationCompat.Builder(app, CHATS)
      .setSmallIcon(R.drawable.ic_notice)
      .setContentTitle(title)
      .setContentText(words)
      .setStyle(NotificationCompat.BigTextStyle().bigText(words))
      .setCategory(NotificationCompat.CATEGORY_STATUS)
      .setContentIntent(open(app, chat, mac))
      .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
      .setPublicVersion(locked)
      .setGroup(GROUP)
      .setAutoCancel(true)
      .build()
    try {
      NotificationManagerCompat.from(app).notify(chat, 1, notice)
    } catch (e: SecurityException) {
      // Permission was taken away a moment ago.
    }
    summarise(Group.Child(chat, "$title: $words", System.currentTimeMillis()), null)
  }

  /** The chat notices still up, as Android has them, also after the process was ended. */
  private fun up(): List<Group.Child> =
    app.getSystemService(NotificationManager::class.java).activeNotifications.mapNotNull {
      val chat = it.tag ?: return@mapNotNull null
      val extras = it.notification.extras
      val line = "${extras.getCharSequence(Notification.EXTRA_TITLE)}: ${extras.getCharSequence(Notification.EXTRA_TEXT)}"
      Group.Child(chat, line, it.postTime)
    }

  /**
   * The notice over the group. [posted] and [gone] are what was just asked of Android, which
   * may not say so yet.
   */
  private fun summarise(posted: Group.Child?, gone: String?) {
    val manager = NotificationManagerCompat.from(app)
    var children = Group.after(up(), posted, gone)
    var older = store.getInt("older", 0)
    while (children.size > MOST) {
      manager.cancel(children.first().chat, 1)
      children = children.drop(1)
      older++
    }
    if (children.isEmpty()) older = 0
    store.edit().putInt("older", older).apply()
    val count = children.size + older
    val up = app.getSystemService(NotificationManager::class.java).activeNotifications
      .any { it.tag == null && it.id == OVER }
    when (Group.over(count, up)) {
      Group.Over.CANCEL -> return manager.cancel(OVER)
      Group.Over.LEAVE -> return
      Group.Over.POST -> {}
    }
    val heading = Group.heading(count)
    val style = NotificationCompat.InboxStyle()
    Group.named(children).forEach { style.addLine(it) }
    Group.rest(count, children)?.let { style.setSummaryText(it) }
    val locked = NotificationCompat.Builder(app, CHATS)
      .setSmallIcon(R.drawable.ic_notice)
      .setContentTitle(heading)
      .build()
    val summary = NotificationCompat.Builder(app, CHATS)
      .setSmallIcon(R.drawable.ic_notice)
      .setContentTitle(heading)
      .setStyle(style)
      .setContentIntent(open(app, null))
      .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
      .setPublicVersion(locked)
      .setGroup(GROUP)
      .setGroupSummary(true)
      // Each chat's own has made the sound.
      .setGroupAlertBehavior(NotificationCompat.GROUP_ALERT_CHILDREN)
      .setAutoCancel(true)
      .build()
    try {
      manager.notify(OVER, summary)
    } catch (e: SecurityException) {
      // Permission was taken away a moment ago.
    }
  }

  /** The chats whose notices are up, one to a line. A swiped one is no longer among them. */
  fun shown(): String {
    val chats = up()
    // Swiped away, the last one leaves the notice over it, which nothing else would take down.
    if (chats.isEmpty()) summarise(null, null)
    return chats.joinToString("\n") { it.chat }
  }

  fun cancel(chat: String) {
    NotificationManagerCompat.from(app).cancel(chat, 1)
    summarise(null, chat)
  }

  /** Takes down every chat's notice; those are the ones with a tag, and the one over them. */
  fun clear() {
    val manager = app.getSystemService(NotificationManager::class.java)
    for (notice in manager.activeNotifications) {
      if (notice.tag != null) manager.cancel(notice.tag, notice.id)
    }
    manager.cancel(OVER)
    store.edit().remove("older").apply()
  }

  /**
   * While a chat is at work the processor is kept awake, so that its end is heard at once. Held
   * for a quarter of an hour from the last word of it, so a Mac that goes away costs no more.
   */
  @Synchronized
  fun working(on: Boolean) {
    val lock = awakeWhileWorking ?: app.getSystemService(PowerManager::class.java)
      .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "lemnos:working")
      .apply { setReferenceCounted(false) }
      .also { awakeWhileWorking = it }
    if (on) lock.acquire(15 * 60_000) else if (lock.isHeld) lock.release()
    if (busy != on) {
      busy = on
      NoticeService.current?.checkLater()
    }
  }

  fun exempt(): Boolean =
    app.getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(app.packageName)

  /** The service's tick came after a gap. [held]: the processor was awake for it. */
  @Synchronized
  fun ticked(elapsed: Long, held: Boolean) {
    val now = System.currentTimeMillis()
    gap = Pair(now - elapsed, now)
    if (held) paused(elapsed)
  }

  /**
   * News of an end at [ended] is late. If the service stopped ticking around then, the phone had
   * Lemnos paused: asleep or frozen, it was not listening.
   */
  @Synchronized
  fun late(ended: Long) {
    val (from, to) = gap ?: return
    if (Pause.covers(from, to, ended)) paused(to - from)
  }

  private fun paused(millis: Long) {
    store.edit()
      .putLong(PAUSED_FOR, millis / 1000)
      .putLong(PAUSED_AT, System.currentTimeMillis())
      .apply()
  }

  fun pausedAt(): Long = store.getLong(PAUSED_AT, 0)

  fun pausedSeconds(): Long =
    if (System.currentTimeMillis() - pausedAt() > RECENT) 0 else store.getLong(PAUSED_FOR, 0)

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
