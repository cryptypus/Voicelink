package expo.modules.voicelinknative

import android.content.Context
import android.media.AudioManager
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import kotlin.concurrent.thread

/**
 * Expo Native Module bridging VoiceLink's Kotlin engines (`VlkStreamEngine`,
 * `VlkP2pEngine`, `VlkDsp`, `VlkDiscovery`, `VlkAudioEngine`) to React Native.
 */
class VoiceLinkNativeModule : Module() {
    private val dspState = VlkDsp.SharedDspState()

    private val streamEngine by lazy {
        VlkStreamEngine(
            dspState = dspState,
            onBanner = { level, msg ->
                sendEvent("onBanner", mapOf("scope" to "stream", "level" to level, "message" to msg))
            },
            onSnapshot = { snap ->
                sendEvent("onStreamSnapshot", snap)
            }
        )
    }

    private val p2pEngine by lazy {
        VlkP2pEngine(
            onBanner = { level, msg ->
                sendEvent("onBanner", mapOf("scope" to "p2p", "level" to level, "message" to msg))
            },
            onSnapshot = { snap ->
                sendEvent("onP2pSnapshot", snap)
            }
        )
    }

    private val discovery by lazy {
        val ctx = appContext.reactContext ?: error("Missing React context")
        VlkDiscovery(ctx) { peers ->
            sendEvent("onPeersUpdated", mapOf("peers" to peers))
        }
    }

    override fun definition() = ModuleDefinition {
        Name("VoiceLinkNative")

        Events("onStreamSnapshot", "onP2pSnapshot", "onBanner", "onPeersUpdated")

        AsyncFunction("startStream") { opts: Map<String, Any?> ->
            val mode = (opts["mode"] as? String) ?: "host"
            val targetHost = (opts["targetHost"] as? String) ?: ""
            val port = ((opts["port"] as? Number)?.toInt()) ?: 48000
            val password = (opts["password"] as? String) ?: ""
            val ipPreference = (opts["ipPreference"] as? String) ?: "auto"
            val sampleRate = ((opts["sampleRate"] as? Number)?.toInt()) ?: 48000
            val stereo = (opts["stereo"] as? Boolean) ?: false
            val frameSamples = ((opts["frameSamples"] as? Number)?.toInt()) ?: 256
            val codec = (opts["codec"] as? String) ?: "pcm16"
            val jitter = ((opts["jitterTargetPackets"] as? Number)?.toInt()) ?: 3
            val monitor = (opts["monitorEnabled"] as? Boolean) ?: false

            val ok = streamEngine.start(
                mode, targetHost, port, password, ipPreference,
                sampleRate, stereo, frameSamples, codec, jitter, monitor
            )
            if (ok) {
                appContext.reactContext?.let {
                    VlkService.start(it, if (mode == "host") "Streaming mic to $targetHost:$port" else "Listening on UDP:$port")
                }
            }
            ok
        }

        AsyncFunction("stopStream") {
            streamEngine.stop()
            appContext.reactContext?.let { VlkService.stop(it) }
        }

        Function("updateDsp") { params: Map<String, Any?> ->
            (params["hpfEnabled"] as? Boolean)?.let { dspState.hpfEnabled = it }
            (params["hpfCutoffHz"] as? Number)?.let { dspState.hpfCutoffHz = it.toFloat() }
            (params["gateEnabled"] as? Boolean)?.let { dspState.gateEnabled = it }
            (params["gateThresholdDb"] as? Number)?.let { dspState.gateThresholdDb = it.toFloat() }
            (params["gateReleaseMs"] as? Number)?.let { dspState.gateReleaseMs = it.toFloat() }
            (params["eqEnabled"] as? Boolean)?.let { dspState.eqEnabled = it }
            (params["eqLowDb"] as? Number)?.let { dspState.eqLowDb = it.toFloat() }
            (params["eqMidDb"] as? Number)?.let { dspState.eqMidDb = it.toFloat() }
            (params["eqHighDb"] as? Number)?.let { dspState.eqHighDb = it.toFloat() }
            (params["compEnabled"] as? Boolean)?.let { dspState.compEnabled = it }
            (params["compThresholdDb"] as? Number)?.let { dspState.compThresholdDb = it.toFloat() }
            (params["compRatio"] as? Number)?.let { dspState.compRatio = it.toFloat() }
            (params["compMakeupDb"] as? Number)?.let { dspState.compMakeupDb = it.toFloat() }
            (params["limiterEnabled"] as? Boolean)?.let { dspState.limiterEnabled = it }
            (params["inputGain"] as? Number)?.let { dspState.inputGain = it.toFloat() }
            (params["txGain"] as? Number)?.let { dspState.txGain = it.toFloat() }
            (params["outputGain"] as? Number)?.let { dspState.outputGain = it.toFloat() }
            (params["muted"] as? Boolean)?.let { dspState.muted.set(it) }
            (params["inputMuted"] as? Boolean)?.let { dspState.inputMuted.set(it) }
            (params["outputMuted"] as? Boolean)?.let { dspState.outputMuted.set(it) }
            (params["pttEnabled"] as? Boolean)?.let { dspState.pttEnabled.set(it) }
            (params["pttPressed"] as? Boolean)?.let { dspState.pttPressed.set(it) }
            (params["monitorEnabled"] as? Boolean)?.let { dspState.monitorEnabled.set(it) }
        }

        Function("setPttPressed") { pressed: Boolean ->
            dspState.pttPressed.set(pressed)
            p2pEngine.pttPressed = pressed
        }

        AsyncFunction("playTestPing") {
            var ok = false
            val t = thread(name = "vlk-ping", isDaemon = true) {
                ok = VlkAudioEngine.playTestPingBlocking(48000)
            }
            t.join(1200)
            ok
        }

        AsyncFunction("startP2pCall") { opts: Map<String, Any?> ->
            val role = (opts["role"] as? String) ?: "host"
            val displayName = (opts["displayName"] as? String) ?: "Android"
            val targetHost = (opts["targetHost"] as? String) ?: ""
            val port = ((opts["port"] as? Number)?.toInt()) ?: 48001
            val passphrase = (opts["passphrase"] as? String) ?: ""
            val ipPreference = (opts["ipPreference"] as? String) ?: "auto"

            p2pEngine.muted = (opts["muted"] as? Boolean) ?: false
            p2pEngine.deafened = (opts["deafened"] as? Boolean) ?: false
            p2pEngine.pttMode = (opts["pttMode"] as? Boolean) ?: false
            p2pEngine.pttReleaseMs = ((opts["pttReleaseMs"] as? Number)?.toInt()) ?: 150
            p2pEngine.vadAuto = (opts["vadAuto"] as? Boolean) ?: true
            p2pEngine.vadThresholdDb = ((opts["vadThresholdDb"] as? Number)?.toFloat()) ?: -40f
            p2pEngine.hpfEnabled = (opts["hpfEnabled"] as? Boolean) ?: true
            p2pEngine.gateEnabled = (opts["gateEnabled"] as? Boolean) ?: true
            p2pEngine.agcLimiterEnabled = (opts["agcLimiterEnabled"] as? Boolean) ?: true
            p2pEngine.callSoundsEnabled = (opts["callSoundsEnabled"] as? Boolean) ?: true
            p2pEngine.peerVolume = ((opts["peerVolume"] as? Number)?.toFloat()) ?: 1.0f

            val ok = p2pEngine.start(role, displayName, targetHost, port, passphrase, ipPreference)
            if (ok) {
                appContext.reactContext?.let {
                    VlkService.start(it, "Encrypted P2P Voice Call active (UDP:$port)")
                }
            }
            ok
        }

        AsyncFunction("stopP2pCall") {
            p2pEngine.stop()
            appContext.reactContext?.let { VlkService.stop(it) }
        }

        Function("updateP2pLive") { update: Map<String, Any?> ->
            (update["muted"] as? Boolean)?.let { p2pEngine.muted = it }
            (update["deafened"] as? Boolean)?.let { p2pEngine.deafened = it }
            (update["pttMode"] as? Boolean)?.let { p2pEngine.pttMode = it }
            (update["pttPressed"] as? Boolean)?.let { p2pEngine.pttPressed = it }
            (update["pttReleaseMs"] as? Number)?.let { p2pEngine.pttReleaseMs = it.toInt() }
            (update["vadAuto"] as? Boolean)?.let { p2pEngine.vadAuto = it }
            (update["vadThresholdDb"] as? Number)?.let { p2pEngine.vadThresholdDb = it.toFloat() }
            (update["hpfEnabled"] as? Boolean)?.let { p2pEngine.hpfEnabled = it }
            (update["gateEnabled"] as? Boolean)?.let { p2pEngine.gateEnabled = it }
            (update["agcLimiterEnabled"] as? Boolean)?.let { p2pEngine.agcLimiterEnabled = it }
            (update["callSoundsEnabled"] as? Boolean)?.let { p2pEngine.callSoundsEnabled = it }
            (update["peerVolume"] as? Number)?.let { p2pEngine.peerVolume = it.toFloat() }
            (update["speakerphone"] as? Boolean)?.let { setSpeaker(it) }
        }

        Function("playAudioCue") { cue: Int ->
            p2pEngine.playCue(cue)
        }

        AsyncFunction("startMicTest") { loopback: Boolean ->
            p2pEngine.startMicTest(loopback)
        }

        AsyncFunction("stopMicTest") {
            p2pEngine.stopMicTest()
        }

        Function("setSpeakerphone") { enabled: Boolean ->
            setSpeaker(enabled)
        }

        AsyncFunction("startLanDiscovery") {
            discovery.start()
        }

        AsyncFunction("stopLanDiscovery") {
            discovery.stop()
        }

        AsyncFunction("getLocalNetworkInfo") {
            VlkDiscovery.getLocalNetworkInfo()
        }

        OnDestroy {
            streamEngine.stop()
            p2pEngine.stop()
            p2pEngine.stopMicTest()
            discovery.stop()
            appContext.reactContext?.let { VlkService.stop(it) }
        }
    }

    private fun setSpeaker(enabled: Boolean) {
        val ctx = appContext.reactContext ?: return
        val am = ctx.getSystemService(Context.AUDIO_SERVICE) as? AudioManager ?: return
        try {
            am.mode = AudioManager.MODE_IN_COMMUNICATION
            @Suppress("DEPRECATION")
            am.isSpeakerphoneOn = enabled
        } catch (_: Exception) {}
    }
}
