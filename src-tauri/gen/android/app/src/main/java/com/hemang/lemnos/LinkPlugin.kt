package com.hemang.lemnos

import android.app.Activity
import android.annotation.SuppressLint
import android.content.ActivityNotFoundException
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import android.util.Log
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import com.google.android.gms.common.moduleinstall.ModuleInstall
import com.google.android.gms.common.moduleinstall.ModuleInstallRequest
import com.google.mlkit.common.MlKitException
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScanner
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import java.io.File

/** What Rust asks of Android: the phone's name, the saved copy's key, the QR scanner, links and
 * the system's settings pages. */
@TauriPlugin
class LinkPlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun deviceName(invoke: Invoke) {
    invoke.resolve(JSObject().put("name", DeviceName.read(activity)))
  }

  /** Opens a link Rust has checked: a web page or a mail address. */
  @Command
  fun openLink(invoke: Invoke) {
    val link = Uri.parse(invoke.getArgs().getString("url"))
    try {
      activity.startActivity(Intent(Intent.ACTION_VIEW, link).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
      invoke.resolve()
    } catch (e: ActivityNotFoundException) {
      invoke.reject("No app on this phone can open that link.")
    }
  }

  /**
   * Opens Android's page for Lemnos's notices, or with `background` the app's own page, where its
   * battery use is allowed. Android 8 and later have the first.
   */
  @Command
  fun noticeSettings(invoke: Invoke) {
    val background = invoke.getArgs().optBoolean("background", false)
    val page = if (!background && Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
      Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
        .putExtra(Settings.EXTRA_APP_PACKAGE, activity.packageName)
    } else {
      Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS)
        .setData(Uri.fromParts("package", activity.packageName, null))
    }
    try {
      activity.startActivity(page.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
      invoke.resolve()
    } catch (e: ActivityNotFoundException) {
      invoke.reject("The phone's settings could not be opened.")
    }
  }

  /**
   * Android's own question whether Lemnos may be left out of battery optimisation, or Lemnos's
   * page in the settings where there is none. Lemnos is not on Play, whose rules limit asking.
   */
  @SuppressLint("BatteryLife")
  @Command
  fun batteryExemption(invoke: Invoke) {
    val app = Uri.fromParts("package", activity.packageName, null)
    for (action in listOf(
      Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS,
      Settings.ACTION_APPLICATION_DETAILS_SETTINGS
    )) {
      try {
        activity.startActivity(Intent(action, app))
        invoke.resolve()
        return
      } catch (e: ActivityNotFoundException) {
        // The next one.
      } catch (e: SecurityException) {
        // The next one.
      }
    }
    invoke.reject("The phone's settings could not be opened.")
  }

  /** One line in logcat, which Rust cannot write to itself. Only the Sandbox asks. */
  @Command
  fun warn(invoke: Invoke) {
    Log.w("Lemnos", invoke.getArgs().getString("message"))
    invoke.resolve()
  }

  @Command
  fun dataKey(invoke: Invoke) {
    try {
      val key = DataKey(File(activity.filesDir, "link-data.key"), KeystoreWrapper()).load()
      val bytes = JSArray()
      for (byte in key) bytes.put(byte.toInt() and 0xff)
      invoke.resolve(JSObject().put("key", bytes))
    } catch (e: Exception) {
      invoke.reject("The phone's key store could not be used.")
    }
  }

  /** Answers when the scanner closes: with the pairing link, or a sentence saying why not. */
  @Command
  fun scan(invoke: Invoke) {
    val services = GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(activity)
    if (services != ConnectionResult.SUCCESS) {
      invoke.reject(Scan.NO_PLAY_SERVICES)
      return
    }
    activity.runOnUiThread {
      val options = GmsBarcodeScannerOptions.Builder()
        .setBarcodeFormats(Barcode.FORMAT_QR_CODE)
        .build()
      val scanner = GmsBarcodeScanning.getClient(activity, options)
      scanner.startScan()
        .addOnSuccessListener { barcode ->
          val link = Scan.link(barcode.rawValue)
          if (link == null) invoke.reject(Scan.NOT_LEMNOS)
          else invoke.resolve(JSObject().put("link", link))
        }
        .addOnCanceledListener { invoke.reject(Scan.CANCELLED) }
        .addOnFailureListener { error ->
          val sentence = Scan.failure((error as? MlKitException)?.errorCode ?: -1)
          if (sentence == Scan.NOT_DOWNLOADED) download(scanner)
          invoke.reject(sentence)
        }
    }
  }

  // Asks Play services for the scanner now, rather than whenever it gets round to it.
  private fun download(scanner: GmsBarcodeScanner) {
    ModuleInstall.getClient(activity)
      .installModules(ModuleInstallRequest.newBuilder().addApi(scanner).build())
  }
}
