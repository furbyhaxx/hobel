package dev.hobel.alarms

import android.content.Context
import android.os.UserManager
import android.util.AtomicFile
import org.json.JSONObject
import java.io.File
import java.nio.charset.StandardCharsets

internal class AlarmStorage(context: Context) {
    private val app = context.applicationContext
    private val device = AtomicFile(File(app.createDeviceProtectedStorageContext().noBackupFilesDir, "hobel_alarm_device.json"))
    private val credential by lazy { AtomicFile(File(app.noBackupFilesDir, "hobel_alarm_private.json")) }

    fun unlocked(): Boolean = app.getSystemService(UserManager::class.java)?.isUserUnlocked == true

    fun device(): JSONObject = read(device)
    fun privateData(): JSONObject {
        check(unlocked()) { "credential storage is locked" }
        return read(credential)
    }
    fun writeDevice(value: JSONObject) = write(device, value)
    fun writePrivate(value: JSONObject) {
        check(unlocked()) { "credential storage is locked" }
        write(credential, value)
    }

    private fun read(file: AtomicFile): JSONObject {
        if (!file.baseFile.exists() && !File(file.baseFile.path + ".bak").exists()) return empty()
        val bytes = file.openRead().use { it.readBytes() }
        check(bytes.size <= 4 * 1024 * 1024) { "alarm store too large" }
        val result = JSONObject(String(bytes, StandardCharsets.UTF_8))
        check(result.getInt("version") == 1) { "unsupported alarm store version" }
        result.getJSONObject("records")
        return result
    }

    private fun write(file: AtomicFile, value: JSONObject) {
        val bytes = value.toString().toByteArray(StandardCharsets.UTF_8)
        check(bytes.size <= 4 * 1024 * 1024) { "alarm store too large" }
        val stream = file.startWrite()
        try {
            stream.write(bytes)
            file.finishWrite(stream)
        } catch (error: Throwable) {
            file.failWrite(stream)
            throw error
        }
    }

    private fun empty() = JSONObject().put("version", 1).put("records", JSONObject())
}
