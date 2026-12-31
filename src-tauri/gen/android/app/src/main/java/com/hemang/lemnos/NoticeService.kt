package com.hemang.lemnos

import android.app.AlarmManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import androidx.core.app.ServiceCompat

/**
 * Keeps the process, and with it the link to the Mac, alive while Lemnos is not in front, so that
 * notices arrive without any push service. It is of the `connectedDevice` kind: the Mac is the
 * person's own device, reached over the network, and Android puts no time limit on that kind.
 */
class NoticeService : Service() {
  private var watcher: ConnectivityManager.NetworkCallback? = null

  // Its delay stands while the processor sleeps, so it wakes nothing.
  private val ticks = Handler(Looper.getMainLooper())
  private var ticked = 0L to 0L
  private val tick = object : Runnable {
    override fun run() {
      val now = SystemClock.elapsedRealtime() to SystemClock.uptimeMillis()
      val (elapsed, uptime) = now.first - ticked.first to now.second - ticked.second
      if (Pause.gap(elapsed)) Notices.ticked(elapsed, Pause.held(uptime))
      ticked = now
      ticks.postDelayed(this, Pause.TICK)
    }
  }

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    Notices.attach(this)
    try {
      val kind = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
        ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE
      } else {
        0
      }
      ServiceCompat.startForeground(this, 1, Notices.listening(this), kind)
    } catch (e: RuntimeException) {
      Log.w("Lemnos", "Android did not let Lemnos listen for notices: ${e.javaClass.simpleName}")
      stopSelf()
      return START_NOT_STICKY
    }
    if (!running) {
      ticked = SystemClock.elapsedRealtime() to SystemClock.uptimeMillis()
      ticks.postDelayed(tick, Pause.TICK)
    }
    running = true
    current = this
    watchNetwork()
    // Android may have started the process for this alone.
    Notices.listen()
    if (intent?.action == CHECK && !LinkBridge.front) {
      // A stream that died while the phone slept is noticed late or never, so it is remade.
      Notices.awake()
      LinkBridge.networkChanged()
    }
    checkLater()
    return START_STICKY
  }

  override fun onDestroy() {
    running = false
    current = null
    ticks.removeCallbacks(tick)
    Notices.working(false)
    getSystemService(AlarmManager::class.java).cancel(check())
    watcher?.let { connectivity()?.unregisterNetworkCallback(it) }
    watcher = null
    super.onDestroy()
  }

  private fun check(): PendingIntent = PendingIntent.getForegroundService(
    this,
    0,
    Intent(this, NoticeService::class.java).setAction(CHECK),
    PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
  )

  // Ordinary timers stand still while the phone sleeps and are no use once it freezes the app;
  // an alarm comes from outside. Android grants exact ones without a further permission to an
  // app left out of battery optimisation, and in deep sleep spaces either kind about nine
  // minutes apart. Often only while a chat works.
  fun checkLater() {
    val alarms = getSystemService(AlarmManager::class.java)
    val at = SystemClock.elapsedRealtime() + if (Notices.busy) CHECK_WORKING else CHECK_EVERY
    val exact = Notices.busy &&
      (Build.VERSION.SDK_INT < Build.VERSION_CODES.S || alarms.canScheduleExactAlarms())
    if (exact) {
      alarms.setExactAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, at, check())
    } else {
      alarms.setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, at, check())
    }
  }

  private fun connectivity() =
    getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager

  // The activity's own watch ends with the activity.
  private fun watchNetwork() {
    if (watcher != null) return
    val changes = NetworkChanges()
    val callback = object : ConnectivityManager.NetworkCallback() {
      override fun onLinkPropertiesChanged(network: Network, properties: LinkProperties) {
        val addresses = properties.linkAddresses.map { it.toString() }.toSet()
        if (changes.seen(network.networkHandle, addresses)) LinkBridge.networkChanged()
      }

      override fun onLost(network: Network) {
        if (changes.lost(network.networkHandle)) LinkBridge.networkChanged()
      }
    }
    try {
      connectivity()?.registerDefaultNetworkCallback(callback)
      watcher = callback
    } catch (e: RuntimeException) {
      // Without it the link still retries by itself.
    }
  }

  companion object {
    private const val CHECK = "com.hemang.lemnos.CHECK_LINK"
    private const val CHECK_EVERY = AlarmManager.INTERVAL_FIFTEEN_MINUTES
    private const val CHECK_WORKING = 2 * 60_000L

    @Volatile var current: NoticeService? = null
      private set

    @Volatile var running = false
      private set
  }
}
