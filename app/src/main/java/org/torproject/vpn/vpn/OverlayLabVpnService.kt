package org.torproject.vpn.vpn

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Intent
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import android.os.SystemClock
import android.system.OsConstants
import android.util.Log
import androidx.core.app.NotificationCompat
import java.io.FileInputStream
import java.io.FileOutputStream
import java.io.IOException
import java.util.concurrent.atomic.AtomicBoolean
import org.torproject.vpn.R
import org.torproject.vpn.overlay.OverlayFrame
import org.torproject.vpn.overlay.OverlayIpv4
import org.torproject.vpn.overlay.VirtualOverlaySwitch

/**
 * Opt-in, lab-only VPN mode for the "network inside a network" experiment.
 *
 * It captures only `10.255.0.0/24` and answers ICMP echo requests for one virtual host
 * (`10.255.0.2`) entirely inside this process: no packet is ever emitted toward a real
 * interface, and the rest of the device's traffic is not routed here. This is a sandbox to
 * exercise [VirtualOverlaySwitch], not a privacy VPN by itself, and it must not run alongside
 * the Tor VPN (Android allows one active VPN interface per app).
 */
class OverlayLabVpnService : VpnService() {
    companion object {
        private val TAG = OverlayLabVpnService::class.java.simpleName
        const val ACTION_START = "org.torproject.vpn.overlay.action.START"
        const val ACTION_STOP = "org.torproject.vpn.overlay.action.STOP"

        private const val CHANNEL_ID = "overlay-lab"
        private const val NOTIFICATION_ID = 4242
        const val TUN_ADDRESS = 0x0AFF_0001L
        const val VIRTUAL_HOST_ADDRESS = 0x0AFF_0002L
        private const val TUN_PORT_ID = "tun"
        private const val ECHO_PORT_ID = "echo"
        private const val HOP_LIMIT = 64
        private const val MAX_PACKET_BYTES = 32_768

        private val running = AtomicBoolean(false)

        fun isRunning(): Boolean = running.get()
    }

    private var descriptor: ParcelFileDescriptor? = null
    private var pumpThread: Thread? = null
    private val keepRunning = AtomicBoolean(false)

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            stopLab()
            return START_NOT_STICKY
        }
        startForeground(NOTIFICATION_ID, buildNotification())
        if (!startLab()) {
            stopLab()
            return START_NOT_STICKY
        }
        return START_STICKY
    }

    override fun onDestroy() {
        keepRunning.set(false)
        running.set(false)
        descriptor?.let { tun -> runCatching { tun.close() } }
        descriptor = null
        super.onDestroy()
    }

    private fun startLab(): Boolean {
        if (running.get()) return true
        val builder = Builder()
            .setSession("Overlay lab")
            .addAddress("10.255.0.1", 24)
            .addRoute("10.255.0.0", 24)
            .allowFamily(OsConstants.AF_INET)
            .setMtu(1500)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            builder.setMetered(false)
        }
        val tun = try {
            builder.establish()
        } catch (e: Exception) {
            Log.e(TAG, "Overlay interface failed (" + e.javaClass.simpleName + ")")
            null
        } ?: return false

        descriptor = tun
        keepRunning.set(true)
        running.set(true)
        pumpThread = Thread({ pump(tun) }, "overlay-lab-pump").also { it.start() }
        return true
    }

    private fun pump(tun: ParcelFileDescriptor) {
        val input = FileInputStream(tun.fileDescriptor)
        val output = FileOutputStream(tun.fileDescriptor)
        val buffer = ByteArray(MAX_PACKET_BYTES)
        val switch = VirtualOverlaySwitch()
        val ready = switch.attachPort(TUN_PORT_ID, TUN_ADDRESS) &&
            switch.attachPort(ECHO_PORT_ID, VIRTUAL_HOST_ADDRESS)
        if (!ready) {
            keepRunning.set(false)
            return
        }
        try {
            while (keepRunning.get()) {
                val read = try {
                    input.read(buffer)
                } catch (_: IOException) {
                    break
                }
                if (read <= 0) break
                val packet = buffer.copyOf(read)
                val header = OverlayIpv4.parse(packet) ?: continue
                val frame = OverlayFrame(
                    sourceAddress = header.sourceAddress,
                    destinationAddress = header.destinationAddress,
                    hopLimit = HOP_LIMIT,
                    payload = packet
                )
                val now = SystemClock.elapsedRealtime()
                for (delivery in switch.submit(now, TUN_PORT_ID, frame)) {
                    if (delivery.portId != ECHO_PORT_ID) continue
                    val reply = OverlayIpv4.buildEchoReply(delivery.frame.payload) ?: continue
                    try {
                        output.write(reply)
                        output.flush()
                    } catch (_: IOException) {
                        return
                    }
                }
            }
        } finally {
            runCatching { input.close() }
            runCatching { output.close() }
            stopLab()
        }
    }

    private fun stopLab() {
        keepRunning.set(false)
        running.set(false)
        descriptor?.let { tun -> runCatching { tun.close() } }
        descriptor = null
        pumpThread = null
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    private fun buildNotification(): Notification {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val manager = getSystemService(NotificationManager::class.java)
            manager?.createNotificationChannel(
                NotificationChannel(
                    CHANNEL_ID,
                    getString(R.string.overlay_lab_channel),
                    NotificationManager.IMPORTANCE_LOW
                )
            )
        }
        val stopIntent = PendingIntent.getService(
            this,
            0,
            Intent(this, OverlayLabVpnService::class.java).setAction(ACTION_STOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setContentTitle(getString(R.string.overlay_lab_title))
            .setContentText(getString(R.string.overlay_lab_message))
            .setSmallIcon(R.drawable.notification)
            .setOngoing(true)
            .addAction(0, getString(R.string.overlay_lab_stop), stopIntent)
            .build()
    }
}
