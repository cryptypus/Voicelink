package expo.modules.voicelinknative

import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.Inet6Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.SocketTimeoutException
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicLong
import kotlin.concurrent.thread
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sqrt

/**
 * UDP:48001 Full-Duplex Encrypted P2P Voice Call Engine.
 * Exact VLK1 protocol compatibility with `voicelink.exe`'s `src/p2p_call.rs`.
 */
class VlkP2pEngine(
    private val onBanner: (String, String) -> Unit,
    private val onSnapshot: (Map<String, Any?>) -> Unit
) {
    companion object {
        const val SAMPLE_RATE = 48_000
        const val FRAME_SAMPLES = 480 // 10 ms mono, fits cleanly under 1280B Tailscale MTU
        const val FLAG_MUTED = 1 shl 0
        const val FLAG_DEAFENED = 1 shl 1
        const val FLAG_PTT_MODE = 1 shl 2
        const val FLAG_SPEAKING = 1 shl 3
    }

    private val stopFlag = AtomicBoolean(true)
    private var worker: Thread? = null
    private var telThread: Thread? = null

    @Volatile private var stateStr = "idle"
    @Volatile private var stateDetail: String? = null
    @Volatile private var peerAddrStr: String? = null
    @Volatile private var fingerprintStr: String? = null
    @Volatile private var peerName = "Peer"
    @Volatile private var peerMuted = false
    @Volatile private var peerDeafened = false
    @Volatile private var peerPttMode = false
    @Volatile private var peerSpeaking = false
    @Volatile private var localSpeaking = false
    @Volatile private var localVu = 0f
    @Volatile private var peerVu = 0f
    @Volatile private var connectedStartMs = 0L

    private val rttUs = AtomicLong(0)
    private val packetsSent = AtomicLong(0)
    private val packetsReceived = AtomicLong(0)
    private val packetsLost = AtomicLong(0)
    private val underruns = AtomicLong(0)

    // Live controllable state
    @Volatile var muted = false
    @Volatile var deafened = false
    @Volatile var pttMode = false
    @Volatile var pttPressed = false
    @Volatile var pttReleaseMs = 150
    @Volatile var vadAuto = true
    @Volatile var vadThresholdDb = -40f
    @Volatile var hpfEnabled = true
    @Volatile var gateEnabled = true
    @Volatile var agcLimiterEnabled = true
    @Volatile var callSoundsEnabled = true
    @Volatile var peerVolume = 1.0f

    private val cueSynth = VlkAudioEngine.CueSynth(SAMPLE_RATE.toFloat())
    private val micTestStop = AtomicBoolean(true)
    private var micTestThread: Thread? = null
    @Volatile private var micTestLoopback = false

    fun playCue(cue: Int) {
        if (callSoundsEnabled) cueSynth.trigger(cue)
    }

    fun start(
        role: String,
        displayName: String,
        targetHost: String,
        port: Int,
        passphrase: String,
        ipPref: String
    ): Boolean {
        stop()
        stopMicTest()
        if (passphrase.trim().length < 4) {
            onBanner("error", "Enter a shared Room Secret Code (at least 4 characters).")
            return false
        }

        packetsSent.set(0); packetsReceived.set(0); packetsLost.set(0); underruns.set(0); rttUs.set(0)
        connectedStartMs = 0L; peerName = "Peer"; peerMuted = false; peerDeafened = false
        peerSpeaking = false; localSpeaking = false; localVu = 0f; peerVu = 0f
        stopFlag.set(false)
        stateStr = if (role == "host") "listening" else "connecting"
        stateDetail = if (role == "host") "Waiting for friend on UDP:$port..." else "Resolving $targetHost..."
        emitSnapshot()

        telThread = thread(name = "vlk-p2p-tel", isDaemon = true) {
            while (!stopFlag.get()) {
                emitSnapshot()
                try { Thread.sleep(66) } catch (_: InterruptedException) { break }
            }
            emitSnapshot()
        }

        worker = thread(name = "vlk-p2p-worker", isDaemon = true) {
            try {
                if (role == "host") {
                    runHost(displayName, port, passphrase, ipPref)
                } else {
                    runJoin(displayName, targetHost, port, passphrase, ipPref)
                }
            } catch (e: Exception) {
                if (!stopFlag.get()) onBanner("error", "P2P call error: ${e.message ?: e.javaClass.simpleName}")
            } finally {
                stopFlag.set(true)
                stateStr = "idle"; stateDetail = null; peerAddrStr = null
                localSpeaking = false; peerSpeaking = false; localVu = 0f; peerVu = 0f
                connectedStartMs = 0L
                emitSnapshot()
            }
        }
        return true
    }

    fun stop() {
        stopFlag.set(true)
        try { worker?.join(1200) } catch (_: InterruptedException) {}
        try { telThread?.interrupt() } catch (_: Exception) {}
        worker = null; telThread = null
        stateStr = "idle"; stateDetail = null; peerAddrStr = null
        connectedStartMs = 0L
        emitSnapshot()
    }

    fun startMicTest(loopback: Boolean): Boolean {
        stopMicTest()
        micTestLoopback = loopback
        micTestStop.set(false)
        micTestThread = thread(name = "vlk-mic-test", isDaemon = true) {
            val rec = VlkAudioEngine.createRecorder(SAMPLE_RATE, 1, FRAME_SAMPLES, voiceComm = true) ?: run {
                onBanner("error", "Microphone unavailable for Mic Test.")
                return@thread
            }
            val player = VlkAudioEngine.createPlayer(SAMPLE_RATE, 1, FRAME_SAMPLES, voiceComm = true)?.apply { play() }
            val shorts = ShortArray(FRAME_SAMPLES)
            rec.startRecording()
            try {
                while (!micTestStop.get() && stopFlag.get()) {
                    val read = rec.read(shorts, 0, FRAME_SAMPLES)
                    if (read > 0) {
                        var sumSq = 0f; var peak = 0f
                        for (i in 0 until read) {
                            val s = shorts[i] / 32768f
                            val a = abs(s)
                            if (a > peak) peak = a
                            sumSq += s * s
                        }
                        val rms = sqrt(sumSq / read)
                        localVu = ((VlkDsp.linearToDb(max(rms, peak * 0.5f)) + 60f) / 60f).coerceIn(0f, 1f)
                        localSpeaking = peak > 0.015f
                        emitSnapshot()
                        if (micTestLoopback && player != null) {
                            player.write(shorts, 0, read)
                        }
                    }
                }
            } finally {
                localVu = 0f; localSpeaking = false
                try { rec.stop(); rec.release() } catch (_: Exception) {}
                try { player?.stop(); player?.release() } catch (_: Exception) {}
                emitSnapshot()
            }
        }
        return true
    }

    fun stopMicTest() {
        micTestStop.set(true)
        try { micTestThread?.join(500) } catch (_: InterruptedException) {}
        micTestThread = null
    }

    fun setMicTestLoopback(enabled: Boolean) {
        micTestLoopback = enabled
    }

    private fun emitSnapshot() {
        val elapsed = if (connectedStartMs > 0L) (System.currentTimeMillis() - connectedStartMs) / 1000.0 else 0.0
        onSnapshot(
            mapOf(
                "state" to stateStr,
                "detail" to stateDetail,
                "peerAddr" to peerAddrStr,
                "fingerprint" to fingerprintStr,
                "codec" to "pcm16",
                "peerName" to peerName,
                "peerMuted" to peerMuted,
                "peerDeafened" to peerDeafened,
                "peerPttMode" to peerPttMode,
                "peerSpeaking" to peerSpeaking,
                "localSpeaking" to localSpeaking,
                "localVu" to localVu.toDouble(),
                "peerVu" to peerVu.toDouble(),
                "rttMs" to (rttUs.get() / 1000.0),
                "packetsSent" to packetsSent.get().toDouble(),
                "packetsReceived" to packetsReceived.get().toDouble(),
                "packetsLost" to packetsLost.get().toDouble(),
                "underruns" to underruns.get().toDouble(),
                "connectedSeconds" to elapsed
            )
        )
    }

    private data class Pend(val hn: ByteArray, val sc: ByteArray, val prefix: ByteArray, val ts: Long)

    private fun runHost(displayName: String, port: Int, passphrase: String, ipPref: String) {
        val socket = DatagramSocket(null).apply {
            reuseAddress = true
            val bindAddr = if (ipPref == "ipv4") InetAddress.getByName("0.0.0.0") else InetAddress.getByName("::")
            try { bind(InetSocketAddress(bindAddr, port)) } catch (_: Exception) { bind(InetSocketAddress(port)) }
            soTimeout = 200
        }
        try {
            val salt = VlkCrypto.randomBytes(16)
            val key = VlkCrypto.SessionKey.derive(passphrase, salt)
            fingerprintStr = key.fingerprint
            val pending = ConcurrentHashMap<String, Pend>()
            val rateLimiter = VlkCrypto.AuthRateLimiter()
            val recvBuf = ByteArray(2048)
            stateStr = "listening"
            onBanner("info", "Call lobby open on UDP:$port (key ${key.fingerprint}). Share your invite link!")

            while (!stopFlag.get()) {
                val dp = DatagramPacket(recvBuf, recvBuf.size)
                try { socket.receive(dp) } catch (_: SocketTimeoutException) { continue }
                if (!VlkCrypto.hasMagic(recvBuf, dp.length)) continue
                val src = dp.socketAddress as InetSocketAddress
                val sk = "${src.address.hostAddress}:${src.port}"
                when (recvBuf[4]) {
                    VlkCrypto.PKT_HELLO -> {
                        val hn = VlkCrypto.Handshake.parseHello(recvBuf, dp.length) ?: continue
                        if (!rateLimiter.isAllowed(src.address)) continue
                        val p = Pend(hn, VlkCrypto.randomBytes(16), VlkCrypto.randomNoncePrefix(), System.currentTimeMillis())
                        pending[sk] = p
                        val ch = VlkCrypto.Handshake.buildChallenge(p.hn, salt, p.sc, p.prefix)
                        try { socket.send(DatagramPacket(ch, ch.size, src)) } catch (_: Exception) {}
                    }
                    VlkCrypto.PKT_AUTH_RESPONSE -> {
                        val p = pending[sk] ?: continue
                        val cfg = VlkCrypto.Handshake.verifyAuthResponse(key, recvBuf, dp.length, p.hn, p.sc)
                        if (cfg == null) {
                            rateLimiter.recordFailure(src.address)
                            val rej = VlkCrypto.Handshake.buildAuthReject(p.hn, VlkCrypto.REJECT_WRONG_PASSWORD)
                            try { socket.send(DatagramPacket(rej, rej.size, src)) } catch (_: Exception) {}
                            continue
                        }
                        rateLimiter.recordSuccess(src.address)
                        val ok = VlkCrypto.Handshake.buildAuthOk(key, p.hn, p.sc, p.prefix)
                        repeat(2) { try { socket.send(DatagramPacket(ok, ok.size, src)) } catch (_: Exception) {} }
                        val streamKey = key.deriveSessionSubkey(p.hn, p.sc, p.prefix)
                        val (hostPrefix, joinerPrefix) = VlkCrypto.directionalNoncePrefixes(p.prefix)
                        VlkCrypto.SessionCipher(streamKey.cloneKey(), hostPrefix).use { tx ->
                            VlkCrypto.SessionCipher(streamKey, joinerPrefix).use { rx ->
                                runFullDuplex(socket, src, displayName, tx, rx, ok)
                            }
                        }
                        break
                    }
                }
            }
            key.close()
        } finally {
            socket.close()
        }
    }

    private fun runJoin(displayName: String, targetHost: String, port: Int, passphrase: String, ipPref: String) {
        val targets = VlkStreamEngine.resolveTargets(targetHost, port, ipPref)
        if (targets.isEmpty()) {
            onBanner("error", "Could not resolve '$targetHost'.")
            return
        }
        val socket = DatagramSocket(null).apply {
            reuseAddress = true
            bind(InetSocketAddress(0))
            soTimeout = 120
        }
        try {
            val hn = VlkCrypto.randomBytes(16)
            val hello = VlkCrypto.Handshake.buildHello(hn)
            stateDetail = "Calling ${VlkStreamEngine.formatPeer(targets[0])}..."
            val recvBuf = ByteArray(2048)
            var ch: VlkCrypto.ChallengePacket? = null
            var target: InetSocketAddress? = null
            val startMs = System.currentTimeMillis()
            var lastSend = 0L

            while (!stopFlag.get() && System.currentTimeMillis() - startMs < 6_000L) {
                val now = System.currentTimeMillis()
                if (now - lastSend >= 300L) {
                    val count = if (now - startMs < 150L) 1 else minOf(targets.size, 4)
                    for (i in 0 until count) {
                        try { socket.send(DatagramPacket(hello, hello.size, targets[i])) } catch (_: Exception) {}
                    }
                    lastSend = now
                }
                try {
                    val dp = DatagramPacket(recvBuf, recvBuf.size)
                    socket.receive(dp)
                    val parsed = VlkCrypto.Handshake.parseChallenge(recvBuf, dp.length)
                    if (parsed != null && parsed.hostNonce.contentEquals(hn)) {
                        ch = parsed; target = dp.socketAddress as InetSocketAddress; break
                    }
                } catch (_: SocketTimeoutException) {}
            }
            if (ch == null || target == null) {
                onBanner("error", "Peer unreachable at ${VlkStreamEngine.formatPeer(targets[0])}.")
                return
            }

            stateDetail = "Deriving Argon2id key..."
            val key = VlkCrypto.SessionKey.derive(passphrase, ch.salt)
            try {
                val cfg = VlkCrypto.HandshakeAudioConfig(SAMPLE_RATE, 1, FRAME_SAMPLES, 0)
                val req = VlkCrypto.Handshake.buildAuthResponse(key, hn, ch.serverChallenge, cfg)
                var ok = false
                val authStart = System.currentTimeMillis()
                var lastAuth = 0L
                while (!stopFlag.get() && System.currentTimeMillis() - authStart < 5_000L) {
                    val now = System.currentTimeMillis()
                    if (now - lastAuth >= 300L) {
                        try { socket.send(DatagramPacket(req, req.size, target)) } catch (_: Exception) {}
                        lastAuth = now
                    }
                    try {
                        val dp = DatagramPacket(recvBuf, recvBuf.size)
                        socket.receive(dp)
                        val rej = VlkCrypto.Handshake.parseAuthReject(recvBuf, dp.length)
                        if (rej != null && rej.first.contentEquals(hn)) {
                            onBanner("error", VlkCrypto.rejectMessage(rej.second))
                            return
                        }
                        if (VlkCrypto.Handshake.verifyAuthOk(key, recvBuf, dp.length, hn, ch.serverChallenge, ch.noncePrefix)) {
                            ok = true; break
                        }
                    } catch (_: SocketTimeoutException) {}
                }
                if (!ok) {
                    if (!stopFlag.get()) onBanner("error", "Wrong passphrase or handshake timed out.")
                    return
                }
                val streamKey = key.deriveSessionSubkey(hn, ch.serverChallenge, ch.noncePrefix)
                val (hostPrefix, joinerPrefix) = VlkCrypto.directionalNoncePrefixes(ch.noncePrefix)
                VlkCrypto.SessionCipher(streamKey.cloneKey(), joinerPrefix).use { tx ->
                    VlkCrypto.SessionCipher(streamKey, hostPrefix).use { rx ->
                        runFullDuplex(socket, target, displayName, tx, rx, null)
                    }
                }
            } finally {
                key.close()
            }
        } finally {
            socket.close()
        }
    }

    private fun currentFlags(): Int {
        var f = 0
        if (muted || deafened) f = f or FLAG_MUTED
        if (deafened) f = f or FLAG_DEAFENED
        if (pttMode) f = f or FLAG_PTT_MODE
        if (localSpeaking) f = f or FLAG_SPEAKING
        return f
    }

    private fun runFullDuplex(
        socket: DatagramSocket,
        peer: InetSocketAddress,
        displayName: String,
        tx: VlkCrypto.SessionCipher,
        rx: VlkCrypto.SessionCipher,
        authOkResend: ByteArray?
    ) {
        val rec = VlkAudioEngine.createRecorder(SAMPLE_RATE, 1, FRAME_SAMPLES, voiceComm = true)
        val player = VlkAudioEngine.createPlayer(SAMPLE_RATE, 1, FRAME_SAMPLES, voiceComm = true)

        peerAddrStr = VlkStreamEngine.formatPeer(peer)
        fingerprintStr = tx.fingerprint
        stateStr = "in_call"
        stateDetail = null
        connectedStartMs = System.currentTimeMillis()
        playCue(VlkAudioEngine.CUE_PEER_JOINED)
        onBanner("success", "P2P call connected to ${peerAddrStr} (key ${tx.fingerprint}).")

        val txSeq = AtomicLong(1)
        val ctrlSeq = AtomicLong(1)
        val sessionStartNs = System.nanoTime()
        val pendingPings = ConcurrentHashMap<Long, Long>()

        val rxThread = thread(name = "vlk-p2p-rx", isDaemon = true) {
            val buf = ByteArray(2048)
            val floats = FloatArray(FRAME_SAMPLES * 2)
            val shorts = ShortArray(FRAME_SAMPLES * 2)
            val replay = VlkCrypto.ReplayWindow()
            var expectedSeq: Long? = null
            var lastMetaSeq = 0L
            var lastPongSeq = 0L
            var warnedCodec = false
            var lastActivity = System.currentTimeMillis()
            val startMs = System.currentTimeMillis()
            socket.soTimeout = 100
            player?.play()

            while (!stopFlag.get()) {
                val now = System.currentTimeMillis()
                if (now - lastActivity > 10_000L) {
                    onBanner("warning", "Peer stopped responding — call ended.")
                    stopFlag.set(true)
                    break
                }
                val dp = DatagramPacket(buf, buf.size)
                try { socket.receive(dp) } catch (_: SocketTimeoutException) { continue }
                if (dp.socketAddress != peer || !VlkCrypto.hasMagic(buf, dp.length)) continue

                when (buf[4]) {
                    VlkCrypto.PKT_AUTH_RESPONSE -> {
                        if (authOkResend != null && now - startMs < 4000L) {
                            try { socket.send(DatagramPacket(authOkResend, authOkResend.size, peer)) } catch (_: Exception) {}
                        }
                    }
                    VlkCrypto.PKT_AUDIO -> {
                        val hdr = VlkCrypto.SessionCipher.peekAudioHeader(buf, dp.length) ?: continue
                        if (replay.check(hdr.seq) != VlkCrypto.ReplayWindow.Result.ACCEPT) continue
                        val dec = rx.decryptAudio(buf, dp.length) ?: continue
                        replay.accept(hdr.seq)
                        lastActivity = now
                        packetsReceived.incrementAndGet()
                        expectedSeq?.let { if (hdr.seq > it) packetsLost.addAndGet(hdr.seq - it) }
                        expectedSeq = hdr.seq + 1L
                        peerMuted = (hdr.flags and FLAG_MUTED) != 0
                        peerDeafened = (hdr.flags and FLAG_DEAFENED) != 0
                        peerPttMode = (hdr.flags and FLAG_PTT_MODE) != 0
                        peerSpeaking = !peerMuted && (hdr.flags and FLAG_SPEAKING) != 0

                        if (hdr.codecId != 0 && !warnedCodec) {
                            warnedCodec = true
                            onBanner("warning", "The PC is sending Opus, which this phone can't play. On the PC, set the call codec to PCM and rejoin.")
                        }
                        if (hdr.codecId == 0 && player != null) {
                            val count = VlkAudioEngine.pcm16LeBytesToFloats(dec.second, dec.second.size, floats)
                            val vol = if (deafened) 0f else peerVolume.coerceIn(0f, 2f)
                            var sumSq = 0f; var peak = 0f
                            for (i in 0 until count) {
                                val p = floats[i] * vol
                                val a = abs(p)
                                if (a > peak) peak = a
                                sumSq += p * p
                                val cue = cueSynth.nextSample()
                                shorts[i] = (VlkDsp.softLimitTanh(p + cue).coerceIn(-1f, 1f) * 32767f).toInt().toShort()
                            }
                            val rms = sqrt(sumSq / max(count, 1))
                            peerVu = ((VlkDsp.linearToDb(max(rms, peak * 0.5f)) + 60f) / 60f).coerceIn(0f, 1f)
                            player.write(shorts, 0, count)
                        }
                    }
                    VlkCrypto.PKT_P2P_META -> {
                        val cp = rx.decryptControl(buf, dp.length) ?: continue
                        if (cp.seq <= lastMetaSeq) continue
                        lastMetaSeq = cp.seq
                        lastActivity = now
                        VlkCrypto.decodeP2pMeta(cp.payload)?.let { (flags, name) ->
                            if (name.isNotEmpty()) peerName = name
                            peerMuted = (flags and FLAG_MUTED) != 0
                            peerDeafened = (flags and FLAG_DEAFENED) != 0
                            peerPttMode = (flags and FLAG_PTT_MODE) != 0
                            peerSpeaking = (flags and FLAG_SPEAKING) != 0
                        }
                    }
                    VlkCrypto.PKT_PING -> {
                        val cp = rx.decryptControl(buf, dp.length) ?: continue
                        val pong = tx.encryptControl(VlkCrypto.PKT_PONG, cp.seq, cp.payload)
                        try { socket.send(DatagramPacket(pong, pong.size, peer)) } catch (_: Exception) {}
                        lastActivity = now
                    }
                    VlkCrypto.PKT_PONG -> {
                        val cp = rx.decryptControl(buf, dp.length) ?: continue
                        if (cp.payload.size >= 8 && cp.seq > lastPongSeq) {
                            val sentUs = VlkCrypto.readLeU64(cp.payload, 0)
                            if (pendingPings.remove(cp.seq) == sentUs) {
                                lastPongSeq = cp.seq
                                val nowUs = (System.nanoTime() - sessionStartNs) / 1000L
                                rttUs.set((nowUs - sentUs).coerceAtLeast(0L))
                                lastActivity = now
                            }
                        }
                    }
                    VlkCrypto.PKT_DISCONNECT -> {
                        rx.decryptControl(buf, dp.length) ?: continue
                        onBanner("info", "Peer left the call.")
                        stopFlag.set(true)
                        break
                    }
                }
            }
        }

        // TX loop on current thread
        val dspState = VlkDsp.SharedDspState()
        val dsp = VlkDsp.VoiceDspProcessor(SAMPLE_RATE.toFloat(), 1)
        val shorts = ShortArray(FRAME_SAMPLES)
        val floats = FloatArray(FRAME_SAMPLES)
        val pcmBytes = ByteArray(FRAME_SAMPLES * 2)
        var lastPingMs = 0L
        var lastMetaMs = 0L
        var lastFlags = -1
        var pttHoldMs = 0L
        var lastFrameMs = System.currentTimeMillis()
        rec?.startRecording()

        try {
            while (!stopFlag.get()) {
                val now = System.currentTimeMillis()
                val dtMs = (now - lastFrameMs).coerceIn(0L, 100L)
                lastFrameMs = now

                dspState.hpfEnabled = hpfEnabled
                dspState.hpfCutoffHz = 80f
                dspState.gateEnabled = gateEnabled
                dspState.compEnabled = agcLimiterEnabled
                dspState.limiterEnabled = agcLimiterEnabled

                if (now - lastPingMs >= 1000L) {
                    val cseq = ctrlSeq.getAndIncrement()
                    val nowUs = (System.nanoTime() - sessionStartNs) / 1000L
                    val payload = ByteArray(8).also { VlkCrypto.writeLeU64(it, 0, nowUs) }
                    pendingPings[cseq] = nowUs
                    val ping = tx.encryptControl(VlkCrypto.PKT_PING, cseq, payload)
                    try { socket.send(DatagramPacket(ping, ping.size, peer)) } catch (_: Exception) {}
                    lastPingMs = now
                }

                val flags = currentFlags()
                if (flags != lastFlags || now - lastMetaMs >= 1000L) {
                    val meta = tx.encryptControl(VlkCrypto.PKT_P2P_META, ctrlSeq.getAndIncrement(), VlkCrypto.encodeP2pMeta(flags, displayName))
                    try { socket.send(DatagramPacket(meta, meta.size, peer)) } catch (_: Exception) {}
                    lastFlags = flags; lastMetaMs = now
                }

                if (rec != null) {
                    val read = rec.read(shorts, 0, FRAME_SAMPLES)
                    if (read == FRAME_SAMPLES) {
                        VlkAudioEngine.shortsToFloats(shorts, read, floats)
                        dsp.processInPlace(floats, dspState)
                        val levelDb = VlkDsp.linearToDb(max(dspState.txRms, dspState.txPeak * 0.5f))
                        val open = when {
                            muted || deafened -> false
                            pttMode -> {
                                if (pttPressed) { pttHoldMs = pttReleaseMs.toLong(); true }
                                else if (pttHoldMs > 0) { pttHoldMs -= dtMs; true }
                                else false
                            }
                            vadAuto -> levelDb >= -42f
                            else -> levelDb >= vadThresholdDb
                        }
                        if (!open) floats.fill(0f)
                        localSpeaking = open && (dspState.txPeak > 0.012f || dspState.txRms > 0.005f)
                        localVu = if (open) ((levelDb + 60f) / 60f).coerceIn(0f, 1f) else 0f

                        val byteLen = VlkAudioEngine.floatsToPcm16LeBytes(floats, read, pcmBytes)
                        val wire = tx.encryptAudio(txSeq.getAndIncrement(), 0, 1, currentFlags(), pcmBytes, byteLen)
                        try {
                            socket.send(DatagramPacket(wire, wire.size, peer))
                            packetsSent.incrementAndGet()
                        } catch (_: Exception) {}
                    }
                } else {
                    Thread.sleep(10)
                }
            }
        } finally {
            try {
                val disc = tx.encryptControl(VlkCrypto.PKT_DISCONNECT, ctrlSeq.getAndIncrement(), "BYE!".toByteArray())
                repeat(3) { try { socket.send(DatagramPacket(disc, disc.size, peer)) } catch (_: Exception) {} }
            } catch (_: Exception) {}
            playCue(VlkAudioEngine.CUE_PEER_LEFT)
            try { rxThread.join(600) } catch (_: InterruptedException) {}
            try { rec?.stop(); rec?.release() } catch (_: Exception) {}
            try { player?.stop(); player?.release() } catch (_: Exception) {}
        }
    }
}
