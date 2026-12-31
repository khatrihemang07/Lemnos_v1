package com.hemang.lemnos

import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest

/**
 * The Kotlin end of the companion link's lifecycle: tells the Rust library when Lemnos is in front
 * and when the phone's network changes. Every call is safe without the library: it does nothing.
 */
object LinkBridge {
  val loaded: Boolean by lazy {
    try {
      System.loadLibrary("lemnos_lib")
      true
    } catch (e: UnsatisfiedLinkError) {
      false
    }
  }

  @JvmStatic private external fun nativeForeground(front: Boolean)

  @JvmStatic private external fun nativeNetworkChanged()

  private val watching =
    Owned<Pair<ConnectivityManager, List<ConnectivityManager.NetworkCallback>>>()
  private val networks = NetworkChanges()

  /** Whether Lemnos is in front, as the activity last said. */
  @Volatile var front = false
    private set

  fun foreground(front: Boolean) {
    this.front = front
    if (loaded) nativeForeground(front)
  }

  fun networkChanged() {
    if (loaded) nativeNetworkChanged()
  }

  private fun report(changed: Boolean) {
    if (changed) networkChanged()
  }

  /**
   * Watches the network the phone is using, VPNs such as Tailscale included, since the Mac may be
   * reachable only through one. Calling it again replaces the earlier registration.
   */
  @Synchronized
  fun watch(context: Context) {
    val connectivity = context.applicationContext
      .getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager ?: return
    val watcher = object : ConnectivityManager.NetworkCallback() {
      override fun onLinkPropertiesChanged(network: Network, properties: LinkProperties) {
        val addresses = properties.linkAddresses.map { it.toString() }.toSet()
        report(networks.seen(network.networkHandle, addresses))
      }

      override fun onLost(network: Network) {
        report(networks.lost(network.networkHandle))
      }
    }
    // Under a VPN, such as Tailscale, the phone's network stays "the same" when Wi-Fi goes: the
    // networks below it say so at once. A request like this leaves the VPN itself out.
    val below = object : ConnectivityManager.NetworkCallback() {
      override fun onLost(network: Network) = report(true)
    }
    try {
      connectivity.registerDefaultNetworkCallback(watcher)
      connectivity.registerNetworkCallback(
        NetworkRequest.Builder().addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET).build(),
        below
      )
    } catch (e: RuntimeException) {
      // Without them the link still retries by itself.
      remove(connectivity to listOf(watcher, below))
      return
    }
    watching.put(context, connectivity to listOf(watcher, below))?.let(::remove)
  }

  /** Stops watching, if [context] is the activity that started it. */
  @Synchronized
  fun unwatch(context: Context) {
    val registered = watching.take(context) ?: return
    remove(registered)
    networks.clear()
  }

  private fun remove(
    registered: Pair<ConnectivityManager, List<ConnectivityManager.NetworkCallback>>
  ) {
    for (watcher in registered.second) {
      try {
        registered.first.unregisterNetworkCallback(watcher)
      } catch (e: IllegalArgumentException) {
        // Already gone, or never registered.
      }
    }
  }
}
