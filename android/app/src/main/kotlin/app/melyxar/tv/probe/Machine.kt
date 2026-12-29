package app.melyxar.tv.probe

import android.app.Activity
import android.app.ActivityManager
import android.content.Context
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import app.melyxar.BuildConfig
import java.io.File
import java.io.IOException
import java.io.RandomAccessFile

/** How much of the compiled code's file is searched for how it was made: it
 *  is written in its first pages. */
private const val HEAD_READ = 64 * 1024

/** What the journal is read against: the television, its screen, and how
 *  the application stands on it. */
internal fun Activity.machineTold(): String {
    @Suppress("DEPRECATION")
    val display = windowManager.defaultDisplay
    val memory = ActivityManager.MemoryInfo().also { getSystemService(ActivityManager::class.java).getMemoryInfo(it) }
    val manager = getSystemService(ActivityManager::class.java)
    val chip = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) "${Build.SOC_MANUFACTURER} ${Build.SOC_MODEL}" else Build.HARDWARE
    val cores = Runtime.getRuntime().availableProcessors()
    val speeds = (0 until cores).mapNotNull { readOrNull(File("/sys/devices/system/cpu/cpu$it/cpufreq/cpuinfo_max_freq"))?.trim()?.toIntOrNull()?.div(1000)?.takeIf { mhz -> mhz > 0 } }
    val animations = Settings.Global.getFloat(contentResolver, Settings.Global.ANIMATOR_DURATION_SCALE, 1f)
    val heat = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) getSystemService(PowerManager::class.java).currentThermalStatus else null
    return listOfNotNull(
        "Melyxar ${BuildConfig.VERSION_NAME}, code ${compiledAs() ?: "compiled one does not know how"}",
        "${Build.MANUFACTURER} ${Build.MODEL} (${Build.DEVICE}), Android ${Build.VERSION.RELEASE}, $chip, $cores cores" +
            if (speeds.isEmpty()) "" else " at ${speeds.distinct().joinToString(" and ")} MHz",
        "memory ${memory.totalMem shr 20} MB, ${memory.availMem shr 20} free, application up to ${manager.memoryClass} MB, using ${used()}" +
            if (manager.isLowRamDevice) ", low on memory by its maker" else "",
        "screen ${screenTold(display.mode.physicalWidth, display.mode.physicalHeight, display.refreshRate)}, window ${window.decorView.width}x${window.decorView.height}," +
            " density ${resources.displayMetrics.densityDpi}, animations x$animations",
        heat?.let { "heat $it of 6" },
    ).joinToString("\n")
}

internal fun screenTold(across: Int, down: Int, rate: Float) = "${across}x$down at ${"%.2f".format(java.util.Locale.ROOT, rate)} Hz"

private fun used(): String {
    val runtime = Runtime.getRuntime()
    return "${(runtime.totalMemory() - runtime.freeMemory()) shr 20} MB and ${android.os.Debug.getNativeHeapAllocatedSize() shr 20} outside"
}

/**
 * How Android compiled the application, `speed-profile` once it has compiled
 * what the application's own profile names and `verify` while it has not,
 * where everything runs slower: read from the head of the compiled code,
 * the system telling nobody but itself on some versions.
 */
private fun Context.compiledAs(): String? {
    val folder = File(applicationInfo.sourceDir).parentFile ?: return null
    val code = File(folder, "oat").listFiles()?.firstNotNullOfOrNull { File(it, "base.odex").takeIf(File::canRead) }
        ?: listOf("arm64", "arm", "x86_64", "x86").map { File(folder, "oat/$it/base.odex") }.firstOrNull(File::canRead)
        ?: return "not compiled"
    return try {
        val head = RandomAccessFile(code, "r").use { file -> ByteArray(minOf(HEAD_READ.toLong(), file.length()).toInt()).also(file::readFully) }
        String(head, Charsets.ISO_8859_1).substringAfter("compiler-filter\u0000", "").substringBefore('\u0000').ifEmpty { null }
    } catch (_: IOException) {
        null
    }
}
