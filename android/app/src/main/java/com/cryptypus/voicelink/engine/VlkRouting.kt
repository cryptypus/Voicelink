package com.cryptypus.voicelink.engine

import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
import android.media.AudioManager
import android.media.AudioRouting
import android.os.Build
import android.os.Handler
import android.os.Looper
import java.lang.ref.WeakReference

/**
 * Manages live input and output audio device routing for all VoiceLink recorders/tracks
 * plus Android 12+ communication device selection for earpiece/speaker/Bluetooth/headset.
 */
object VlkRouting {
    data class DeviceChoice(
        val id: Int, // -1 means System Default
        val label: String,
        val detail: String,
        val kind: String, // "default", "speaker", "earpiece", "bluetooth", "wired", "usb", "mic"
        val device: AudioDeviceInfo?
    )

    private class Client(val ref: WeakReference<AudioRouting>, val input: Boolean)

    private val clients = mutableListOf<Client>()
    @Volatile var input: AudioDeviceInfo? = null
        private set
    @Volatile var output: AudioDeviceInfo? = null
        private set
    @Volatile var inputId: Int = -1
        private set
    @Volatile var outputId: Int = -1
        private set

    private var deviceCallback: AudioDeviceCallback? = null

    @Synchronized
    fun attach(route: AudioRouting, isInput: Boolean) {
        clients.removeAll { it.ref.get() == null }
        clients.add(Client(WeakReference(route), isInput))
        applyPreferred(route, if (isInput) input else output)
    }

    @Synchronized
    fun selectInput(choice: DeviceChoice?) {
        input = choice?.device
        inputId = choice?.id ?: -1
        clients.removeAll { it.ref.get() == null }
        clients.forEach { c ->
            if (c.input) c.ref.get()?.let { applyPreferred(it, input) }
        }
    }

    @Synchronized
    fun selectOutput(audioManager: AudioManager, choice: DeviceChoice?, inCallOrComm: Boolean) {
        output = choice?.device
        outputId = choice?.id ?: -1
        clients.removeAll { it.ref.get() == null }
        clients.forEach { c ->
            if (!c.input) c.ref.get()?.let { applyPreferred(it, output) }
        }
        if (inCallOrComm) {
            applyCommunicationRoute(audioManager, choice?.device, fallbackSpeaker = choice?.kind == "speaker")
        }
    }

    fun applyCommunicationRoute(audioManager: AudioManager, device: AudioDeviceInfo?, fallbackSpeaker: Boolean) {
        try {
            audioManager.mode = AudioManager.MODE_IN_COMMUNICATION
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                if (device != null) {
                    val available = audioManager.availableCommunicationDevices
                    val match = available.firstOrNull { it.id == device.id }
                        ?: available.firstOrNull { it.type == device.type }
                    if (match != null) {
                        audioManager.setCommunicationDevice(match)
                        return
                    }
                }
                if (fallbackSpeaker) {
                    val spk = audioManager.availableCommunicationDevices
                        .firstOrNull { it.type == AudioDeviceInfo.TYPE_BUILTIN_SPEAKER }
                    if (spk != null) {
                        audioManager.setCommunicationDevice(spk)
                        return
                    }
                } else {
                    audioManager.clearCommunicationDevice()
                    return
                }
            }
            @Suppress("DEPRECATION")
            audioManager.isSpeakerphoneOn = fallbackSpeaker
        } catch (_: Exception) {}
    }

    fun applySpeakerFlag(audioManager: AudioManager, speakerOn: Boolean) {
        val chosen = output
        if (chosen != null && chosen.type != AudioDeviceInfo.TYPE_BUILTIN_SPEAKER && chosen.type != AudioDeviceInfo.TYPE_BUILTIN_EARPIECE) {
            if (!speakerOn) {
                applyCommunicationRoute(audioManager, chosen, fallbackSpeaker = false)
                return
            }
        }
        val targetType = if (speakerOn) AudioDeviceInfo.TYPE_BUILTIN_SPEAKER else AudioDeviceInfo.TYPE_BUILTIN_EARPIECE
        val dev = try {
            audioManager.getDevices(AudioManager.GET_DEVICES_OUTPUTS).firstOrNull { it.type == targetType }
        } catch (_: Exception) { null }
        applyCommunicationRoute(audioManager, dev, fallbackSpeaker = speakerOn)
    }

    fun clearCommunicationRoute(audioManager: AudioManager) {
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                audioManager.clearCommunicationDevice()
            }
        } catch (_: Exception) {}
    }

    fun listDevices(audioManager: AudioManager, isInput: Boolean): List<DeviceChoice> {
        val out = mutableListOf<DeviceChoice>()
        out.add(
            DeviceChoice(
                id = -1,
                label = "System Default",
                detail = if (isInput) "Let Android pick active mic" else "Follow active audio route",
                kind = "default",
                device = null
            )
        )
        val raw = try {
            audioManager.getDevices(if (isInput) AudioManager.GET_DEVICES_INPUTS else AudioManager.GET_DEVICES_OUTPUTS)
        } catch (_: Exception) { emptyArray() }

        val seenKeys = mutableSetOf<String>()
        for (d in raw) {
            if (!isEligibleType(d.type, isInput)) continue
            val (baseLabel, detail, kind) = describeDevice(d, isInput)
            val key = "$kind|$baseLabel"
            if (!seenKeys.add(key)) continue
            out.add(DeviceChoice(id = d.id, label = baseLabel, detail = detail, kind = kind, device = d))
        }
        return out
    }

    fun currentLabel(audioManager: AudioManager, isInput: Boolean): DeviceChoice {
        val list = listDevices(audioManager, isInput)
        val wantedId = if (isInput) inputId else outputId
        val match = list.firstOrNull { it.id == wantedId }
        if (match != null) return match
        if (wantedId != -1) {
            // Selected device was unplugged; fall back cleanly.
            if (isInput) selectInput(null) else {
                output = null
                outputId = -1
            }
        }
        return list.first()
    }

    fun registerCallback(audioManager: AudioManager, onChanged: () -> Unit) {
        unregisterCallback(audioManager)
        val cb = object : AudioDeviceCallback() {
            override fun onAudioDevicesAdded(addedDevices: Array<out AudioDeviceInfo>?) = onChanged()
            override fun onAudioDevicesRemoved(removedDevices: Array<out AudioDeviceInfo>?) = onChanged()
        }
        deviceCallback = cb
        try {
            audioManager.registerAudioDeviceCallback(cb, Handler(Looper.getMainLooper()))
        } catch (_: Exception) {}
    }

    fun unregisterCallback(audioManager: AudioManager) {
        deviceCallback?.let {
            try { audioManager.unregisterAudioDeviceCallback(it) } catch (_: Exception) {}
        }
        deviceCallback = null
    }

    private fun applyPreferred(route: AudioRouting, device: AudioDeviceInfo?) {
        try { route.setPreferredDevice(device) } catch (_: Exception) {}
    }

    private fun isEligibleType(type: Int, isInput: Boolean): Boolean = if (isInput) {
        when (type) {
            AudioDeviceInfo.TYPE_BUILTIN_MIC,
            AudioDeviceInfo.TYPE_WIRED_HEADSET,
            AudioDeviceInfo.TYPE_BLUETOOTH_SCO,
            AudioDeviceInfo.TYPE_USB_DEVICE,
            AudioDeviceInfo.TYPE_USB_HEADSET -> true
            else -> Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && type == AudioDeviceInfo.TYPE_BLE_HEADSET
        }
    } else {
        when (type) {
            AudioDeviceInfo.TYPE_BUILTIN_EARPIECE,
            AudioDeviceInfo.TYPE_BUILTIN_SPEAKER,
            AudioDeviceInfo.TYPE_WIRED_HEADSET,
            AudioDeviceInfo.TYPE_WIRED_HEADPHONES,
            AudioDeviceInfo.TYPE_BLUETOOTH_SCO,
            AudioDeviceInfo.TYPE_BLUETOOTH_A2DP,
            AudioDeviceInfo.TYPE_USB_DEVICE,
            AudioDeviceInfo.TYPE_USB_HEADSET -> true
            else -> Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
                (type == AudioDeviceInfo.TYPE_BLE_HEADSET || type == AudioDeviceInfo.TYPE_BLE_SPEAKER)
        }
    }

    private fun describeDevice(d: AudioDeviceInfo, isInput: Boolean): Triple<String, String, String> {
        val rawName = try { d.productName?.toString()?.trim().orEmpty() } catch (_: Exception) { "" }
        val cleanName = if (rawName.isNotBlank() && !rawName.equals("android", true) && rawName.length <= 28) rawName else ""
        return when (d.type) {
            AudioDeviceInfo.TYPE_BUILTIN_MIC -> Triple("Phone Microphone", "Built-in capsule", "mic")
            AudioDeviceInfo.TYPE_BUILTIN_SPEAKER -> Triple("Speakerphone", "Built-in loudspeaker", "speaker")
            AudioDeviceInfo.TYPE_BUILTIN_EARPIECE -> Triple("Earpiece", "Top phone receiver", "earpiece")
            AudioDeviceInfo.TYPE_WIRED_HEADSET -> Triple(
                if (cleanName.isNotBlank()) cleanName else "Wired Headset",
                if (isInput) "3.5mm / adapter mic" else "3.5mm / adapter audio",
                "wired"
            )
            AudioDeviceInfo.TYPE_WIRED_HEADPHONES -> Triple(
                if (cleanName.isNotBlank()) cleanName else "Wired Headphones",
                "Analog stereo output",
                "wired"
            )
            AudioDeviceInfo.TYPE_BLUETOOTH_SCO, AudioDeviceInfo.TYPE_BLUETOOTH_A2DP -> Triple(
                if (cleanName.isNotBlank()) cleanName else "Bluetooth Audio",
                if (d.type == AudioDeviceInfo.TYPE_BLUETOOTH_SCO) "Hands-free voice" else "Bluetooth media",
                "bluetooth"
            )
            AudioDeviceInfo.TYPE_USB_DEVICE, AudioDeviceInfo.TYPE_USB_HEADSET -> Triple(
                if (cleanName.isNotBlank()) cleanName else "USB Audio",
                if (isInput) "External USB mic" else "External USB output",
                "usb"
            )
            else -> {
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
                    (d.type == AudioDeviceInfo.TYPE_BLE_HEADSET || d.type == AudioDeviceInfo.TYPE_BLE_SPEAKER)
                ) {
                    Triple(
                        if (cleanName.isNotBlank()) cleanName else "LE Audio Device",
                        "Bluetooth LE Audio",
                        "bluetooth"
                    )
                } else {
                    Triple(cleanName.ifBlank { "Audio Device" }, "External route", if (isInput) "mic" else "speaker")
                }
            }
        }
    }
}
