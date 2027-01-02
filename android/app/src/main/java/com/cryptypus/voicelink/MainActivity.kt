package com.cryptypus.voicelink

import android.Manifest
import android.app.Activity
import android.app.Dialog
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.media.AudioManager
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.Editable
import android.text.TextUtils
import android.text.TextWatcher
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.Window
import android.view.WindowManager
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.TextView
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.cryptypus.voicelink.engine.LocalInterface
import com.cryptypus.voicelink.engine.LocalNetInfo
import com.cryptypus.voicelink.engine.VlkAudioEngine
import com.cryptypus.voicelink.engine.VlkCamera
import com.cryptypus.voicelink.engine.VlkDiscovery
import com.cryptypus.voicelink.engine.VlkDsp
import com.cryptypus.voicelink.engine.VlkLocalNet
import com.cryptypus.voicelink.engine.VlkP2pEngine
import com.cryptypus.voicelink.engine.VlkRouting
import com.cryptypus.voicelink.engine.VlkScreenShare
import com.cryptypus.voicelink.engine.VlkService
import com.cryptypus.voicelink.engine.VlkStreamEngine
import com.cryptypus.voicelink.ui.AmbientBackdropView
import com.cryptypus.voicelink.ui.CallStage
import com.cryptypus.voicelink.ui.DockActionView
import com.cryptypus.voicelink.ui.DockGlyph
import com.cryptypus.voicelink.ui.DockGlyphView
import com.cryptypus.voicelink.ui.GlassSwitch
import com.cryptypus.voicelink.ui.LatencyGraphView
import com.cryptypus.voicelink.ui.LiquidCallButton
import com.cryptypus.voicelink.ui.MeterBarView
import com.cryptypus.voicelink.ui.NO_SWIPE
import com.cryptypus.voicelink.ui.SPRING
import com.cryptypus.voicelink.ui.SlidingPill
import com.cryptypus.voicelink.ui.StatusDotView
import com.cryptypus.voicelink.ui.SwipePager
import com.cryptypus.voicelink.ui.VideoStageView
import com.cryptypus.voicelink.ui.VlkPalette
import com.cryptypus.voicelink.ui.VlkThemes
import com.cryptypus.voicelink.ui.WaveformScopeView
import com.cryptypus.voicelink.ui.addDivider
import com.cryptypus.voicelink.ui.addGap
import com.cryptypus.voicelink.ui.addHGap
import com.cryptypus.voicelink.ui.applyGlassBlur
import com.cryptypus.voicelink.ui.dp
import com.cryptypus.voicelink.ui.glass
import com.cryptypus.voicelink.ui.makeButton
import com.cryptypus.voicelink.ui.makeCard
import com.cryptypus.voicelink.ui.makeInput
import com.cryptypus.voicelink.ui.makeRow
import com.cryptypus.voicelink.ui.makeSliderRow
import com.cryptypus.voicelink.ui.makeText
import com.cryptypus.voicelink.ui.makeToggleRow
import com.cryptypus.voicelink.ui.pressable
import com.cryptypus.voicelink.ui.roundedBg
import com.cryptypus.voicelink.ui.withAlpha
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.atomic.AtomicBoolean
import kotlin.concurrent.thread
import kotlin.math.sqrt

class MainActivity : AppCompatActivity() {

    private companion object {
        const val REQ_MEDIA_PROJECTION = 48091
        const val REQ_PERMS_AUDIO = 48092
        const val REQ_PERMS_CAM = 48093
        const val PREFS = "voicelink_prefs"

        const val PAGE_STREAM = 0
        const val PAGE_STUDIO = 1
        const val PAGE_CALL = 2
    }

    private val mainHandler = Handler(Looper.getMainLooper())
    private val dspState = VlkDsp.SharedDspState()
    private val prefs by lazy { getSharedPreferences(PREFS, Context.MODE_PRIVATE) }
    private val audioManager by lazy { getSystemService(Context.AUDIO_SERVICE) as AudioManager }

    // Core engines
    private lateinit var screenShare: VlkScreenShare
    private lateinit var camera: VlkCamera
    private lateinit var p2pEngine: VlkP2pEngine
    private lateinit var streamEngine: VlkStreamEngine
    private lateinit var discovery: VlkDiscovery

    // Persisted user preferences
    private var darkMode = true
    private var palette: VlkPalette = VlkThemes.OLED_DARK
    private var activePage = PAGE_CALL
    private var browsingCallInBackground = false

    private var p2pRoleHost = true
    private var p2pDisplayName = "Android"
    private var p2pTargetHost = ""
    private var p2pPort = 48001
    private var p2pSecret = ""
    private var p2pRemember = false
    private var p2pPttMode = false
    private var p2pVadAuto = true
    private var p2pVadThreshDb = -40f
    private var p2pGate = false
    private var p2pHpf = true
    private var p2pAgc = true
    private var p2pCallSounds = true
    private var p2pPeerVol = 1.0f
    private var p2pMuted = false
    private var p2pDeafened = false
    private var speakerOn = true
    private var selectedHostIp = ""

    private var streamRoleHost = true
    private var streamTargetHost = "192.168.1.100"
    private var streamPort = 48000
    private var streamSecret = ""
    private var streamRemember = false

    private var showP2pSecret = false
    private var showStreamSecret = false
    private var activePreset = "Clean"

    // Live runtime state
    private var localNet = LocalNetInfo(null, emptyList(), emptyList(), emptyList())
    private var discoveredPeers: List<Map<String, Any?>> = emptyList()
    private var bannerLevel: String? = null
    private var bannerMsg: String? = null
    private val eventLog = ArrayDeque<String>()

    private var p2pSnap: Map<String, Any?> = emptyMap()
    private var streamSnap: Map<String, Any?> = emptyMap()
    private var peerScreenSharing = false
    private var selfScreenSharing = false
    private var peerCameraOn = false
    private var selfCameraOn = false
    private var facingFront = true
    private var liveSessionStartMs = 0L

    private var screenW = 0
    private var screenH = 0
    private var screenFps = 0.0
    private var screenKbps = 0.0
    private var camW = 0
    private var camH = 0
    private var camFps = 0.0
    private var camKbps = 0.0

    @Volatile private var lastScreenBmp: Bitmap? = null
    @Volatile private var lastCamBmp: Bitmap? = null
    @Volatile private var lastSelfBmp: Bitmap? = null
    @Volatile private var micTestLevel = 0f
    private var micTestStop: (() -> Unit)? = null
    private var micLoopback = false
    private var previousAudioMode: Int? = null
    private var lastCallActiveRendered = false
    private var lastStatsTextMs = 0L
    private var lastRttSampleMs = 0L
    private val rttRing = ArrayDeque<Float>(60)
    private var pendingPermAction: (() -> Unit)? = null

    private var isRewritingP2pHost = false
    private var isRewritingStreamHost = false

    // Persistent shell view refs
    private lateinit var backdropView: AmbientBackdropView
    private lateinit var rootFrame: FrameLayout
    private lateinit var contentColumn: LinearLayout
    private lateinit var topBarView: View
    private lateinit var topStatusDot: StatusDotView
    private lateinit var topStatusTv: TextView
    private lateinit var returnCallBar: LinearLayout
    private lateinit var returnCallTv: TextView
    private lateinit var bannerBox: LinearLayout
    private lateinit var bannerTv: TextView
    private lateinit var pager: SwipePager
    private lateinit var navBar: SlidingPill
    private lateinit var navBarHolder: FrameLayout

    // Page 0: Stream refs
    private lateinit var streamPageContainer: LinearLayout
    private var streamHeroDot: StatusDotView? = null
    private var streamHeroTitleTv: TextView? = null
    private var streamHeroSubTv: TextView? = null
    private var streamHeroFpTv: TextView? = null
    private var streamHeroMeter: MeterBarView? = null
    private var streamHostInput: EditText? = null
    private var streamPortInput: EditText? = null
    private var streamSecretInput: EditText? = null
    private var streamToggleSecretTv: TextView? = null
    private var streamActionBtn: TextView? = null
    private var streamRoleHintTv: TextView? = null

    // Page 1: Studio refs
    private lateinit var studioPageContainer: LinearLayout
    private var studioScopeView: WaveformScopeView? = null
    private var studioInMeter: MeterBarView? = null
    private var studioTxMeter: MeterBarView? = null
    private var studioOutMeter: MeterBarView? = null
    private var studioGateBadge: TextView? = null
    private var studioGrBadge: TextView? = null
    private var studioClipBadge: TextView? = null
    private var studioInputDevTv: TextView? = null
    private var studioInputDevSubTv: TextView? = null
    private var studioOutputDevTv: TextView? = null
    private var studioOutputDevSubTv: TextView? = null
    private var studioPingBtn: TextView? = null
    private var studioMuteSw: GlassSwitch? = null
    private var studioDeafenSw: GlassSwitch? = null
    private var studioMonitorSw: GlassSwitch? = null
    private var studioPttSw: GlassSwitch? = null
    private var studioPttPad: TextView? = null
    private var studioMicCheckBtn: TextView? = null
    private var studioMicMeter: MeterBarView? = null
    private var studioFxPresetButtons = mutableMapOf<String, TextView>()
    private var studioLatencyGraph: LatencyGraphView? = null
    private var studioLatencySummaryTv: TextView? = null
    private var studioStatsTv: TextView? = null
    private var studioLogTv: TextView? = null
    private var studioHpfSw: GlassSwitch? = null
    private var studioGateSw: GlassSwitch? = null
    private var studioEqSw: GlassSwitch? = null
    private var studioCompSw: GlassSwitch? = null
    private var studioLimiterSw: GlassSwitch? = null
    private var studioEqLowSeek: SeekBar? = null
    private var studioEqMidSeek: SeekBar? = null
    private var studioEqHighSeek: SeekBar? = null
    private var studioHpfSeek: SeekBar? = null
    private var studioGateSeek: SeekBar? = null
    private var studioCompThreshSeek: SeekBar? = null
    private var studioCompRatioSeek: SeekBar? = null
    private var studioCompMakeupSeek: SeekBar? = null

    // Page 2: Call refs
    private lateinit var callPageHost: FrameLayout
    private var callSetupScroll: ScrollView? = null
    private var callActiveContainer: LinearLayout? = null
    private var callSetupTitleTv: TextView? = null
    private var callHostSection: LinearLayout? = null
    private var callJoinSection: LinearLayout? = null
    private var callIpListBox: LinearLayout? = null
    private var callInvitePreviewTv: TextView? = null
    private var callJoinPeersBox: LinearLayout? = null
    private var callTargetInput: EditText? = null
    private var callPortInput: EditText? = null
    private var callSecretInput: EditText? = null
    private var callToggleSecretTv: TextView? = null
    private var callOrb: LiquidCallButton? = null
    private var callOrbCaptionTv: TextView? = null
    private var callMicBtn: TextView? = null
    private var callMicLoopBtn: TextView? = null
    private var callMicMeter: MeterBarView? = null

    // Active P2P Call refs
    private var stage: CallStage? = null
    private var activeStatusDot: StatusDotView? = null
    private var activeTitleTv: TextView? = null
    private var activeRttChipTv: TextView? = null
    private var activeTimerTv: TextView? = null
    private var activeFpTv: TextView? = null
    private var activePttPad: TextView? = null
    private var btnMute: DockActionView? = null
    private var btnCam: DockActionView? = null
    private var btnSpeaker: DockActionView? = null
    private var btnShare: DockActionView? = null
    private var btnEnd: DockActionView? = null

    // Dialog refs
    private var fsDialog: Dialog? = null
    private var fsVideoView: VideoStageView? = null
    private var fsMode: String? = null
    private var settingsDialog: Dialog? = null
    private var settingsPeersBox: LinearLayout? = null
    private var settingsNetBox: LinearLayout? = null

    private val bannerAutoHide = Runnable { clearBanner() }

    private val micMeterUpdater = object : Runnable {
        override fun run() {
            if (micTestStop == null) return
            val lv = micTestLevel
            callMicMeter?.level = lv
            studioMicMeter?.level = lv
            if (activePage == PAGE_STUDIO && p2pState() == "idle" && !streamEngine.isRunning()) {
                studioInMeter?.level = lv
                studioScopeView?.updateFromScope({ 0 }, fallbackVu = lv)
            }
            mainHandler.postDelayed(this, 45L)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        loadPrefs()
        palette = if (darkMode) VlkThemes.OLED_DARK else VlkThemes.LIGHT
        localNet = VlkLocalNet.inspect()
        initEngines()
        VlkService.controls = callControls
        handleDeepLink(intent)
        buildShell()
        VlkRouting.registerCallback(audioManager) {
            mainHandler.post { refreshDeviceLabels() }
        }
        discovery.start()
        updateChromeVisibility(animate = false)
        updateLiveTelemetryViews(forceText = true)
        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                when {
                    activePage != PAGE_CALL -> {
                        if (p2pState() != "idle") browsingCallInBackground = false
                        goToPage(PAGE_CALL, animated = true)
                    }
                    browsingCallInBackground && p2pState() != "idle" -> {
                        browsingCallInBackground = false
                        updateChromeVisibility(animate = true)
                    }
                    else -> {
                        isEnabled = false
                        onBackPressedDispatcher.onBackPressed()
                        isEnabled = true
                    }
                }
            }
        })
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        if (handleDeepLink(intent)) {
            goToPage(PAGE_CALL, animated = true)
        }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (::backdropView.isInitialized) {
            backdropView.setAnimating(hasFocus)
        }
    }

    override fun onResume() {
        super.onResume()
        if (::backdropView.isInitialized) backdropView.setAnimating(true)
        refreshHostAddresses()
        refreshDeviceLabels()
    }

    override fun onPause() {
        if (::backdropView.isInitialized) backdropView.setAnimating(false)
        super.onPause()
    }

    private fun handleDeepLink(intent: Intent?): Boolean {
        val uri = intent?.data ?: return false
        if (!uri.scheme.equals("voicelink", ignoreCase = true)) return false
        val parsed = VlkLocalNet.parseInvite(uri.toString()) ?: return false
        p2pRoleHost = false
        p2pTargetHost = parsed.host
        parsed.port?.let { p2pPort = it }
        savePrefs()
        if (::callPageHost.isInitialized) {
            isRewritingP2pHost = true
            callTargetInput?.setText(p2pTargetHost)
            callPortInput?.setText(p2pPort.toString())
            isRewritingP2pHost = false
            applyCallRoleUi()
        }
        showBanner("success", "Invite loaded • ${parsed.host} • UDP $p2pPort")
        return true
    }

    private fun loadPrefs() {
        darkMode = prefs.getBoolean("darkMode", true)
        p2pDisplayName = prefs.getString("p2pDisplayName", "Android") ?: "Android"
        p2pTargetHost = prefs.getString("p2pTargetHost", "") ?: ""
        p2pPort = prefs.getInt("p2pPort", 48001)
        p2pRemember = prefs.getBoolean("p2pRemember", false)
        if (p2pRemember) p2pSecret = prefs.getString("p2pSecret", "") ?: ""
        p2pPttMode = prefs.getBoolean("p2pPttMode", false)
        p2pVadAuto = prefs.getBoolean("p2pVadAuto", true)
        p2pVadThreshDb = prefs.getFloat("p2pVadThreshDb", -40f)
        p2pGate = prefs.getBoolean("p2pGate", false)
        p2pHpf = prefs.getBoolean("p2pHpf", true)
        p2pAgc = prefs.getBoolean("p2pAgc", true)
        p2pCallSounds = prefs.getBoolean("p2pCallSounds", true)
        p2pPeerVol = prefs.getFloat("p2pPeerVol", 1.0f)
        selectedHostIp = prefs.getString("selectedHostIp", "") ?: ""
        streamTargetHost = prefs.getString("streamTargetHost", "192.168.1.100") ?: "192.168.1.100"
        streamPort = prefs.getInt("streamPort", 48000)
        streamRemember = prefs.getBoolean("streamRemember", false)
        if (streamRemember) streamSecret = prefs.getString("streamSecret", "") ?: ""
        dspState.hpfEnabled = p2pHpf
        dspState.gateEnabled = p2pGate
        dspState.limiterEnabled = p2pAgc
    }

    private fun savePrefs() {
        prefs.edit().apply {
            putBoolean("darkMode", darkMode)
            putString("p2pDisplayName", p2pDisplayName)
            putString("p2pTargetHost", p2pTargetHost)
            putInt("p2pPort", p2pPort)
            putBoolean("p2pRemember", p2pRemember)
            putString("p2pSecret", if (p2pRemember) p2pSecret else "")
            putBoolean("p2pPttMode", p2pPttMode)
            putBoolean("p2pVadAuto", p2pVadAuto)
            putFloat("p2pVadThreshDb", p2pVadThreshDb)
            putBoolean("p2pGate", p2pGate)
            putBoolean("p2pHpf", p2pHpf)
            putBoolean("p2pAgc", p2pAgc)
            putBoolean("p2pCallSounds", p2pCallSounds)
            putFloat("p2pPeerVol", p2pPeerVol)
            putString("selectedHostIp", selectedHostIp)
            putString("streamTargetHost", streamTargetHost)
            putInt("streamPort", streamPort)
            putBoolean("streamRemember", streamRemember)
            putString("streamSecret", if (streamRemember) streamSecret else "")
            apply()
        }
    }

    private fun initEngines() {
        screenShare = VlkScreenShare(
            context = applicationContext,
            onScreenFrame = { ev ->
                val bmp = ev["bitmap"] as? Bitmap ?: return@VlkScreenShare
                lastScreenBmp = bmp
                screenW = (ev["width"] as? Number)?.toInt() ?: bmp.width
                screenH = (ev["height"] as? Number)?.toInt() ?: bmp.height
                screenFps = (ev["fps"] as? Number)?.toDouble() ?: 0.0
                screenKbps = (ev["kbps"] as? Number)?.toDouble() ?: 0.0
                mainHandler.post {
                    if (peerScreenSharing || screenShare.peerSharing.get()) {
                        peerScreenSharing = true
                        stage?.let {
                            it.sharing(true)
                            it.screen.setBadge("${screenW}×${screenH} • ${screenFps.toInt()} FPS")
                            it.screen.frame(bmp)
                        }
                    }
                    if (fsMode == "screen") fsVideoView?.setBitmapFrame(bmp)
                }
            },
            onScreenState = { st ->
                val peer = st["peerSharing"] as? Boolean ?: false
                val self = st["selfSharing"] as? Boolean ?: false
                mainHandler.post {
                    peerScreenSharing = peer
                    selfScreenSharing = self
                    stage?.sharing(peer)
                    if (!peer) {
                        lastScreenBmp = null
                        if (fsMode == "screen") closeFullscreen()
                    }
                    updateDockButtons()
                    refreshNotification()
                }
            },
            onBanner = { lvl, msg -> mainHandler.post { showBanner(lvl, msg) } }
        )

        camera = VlkCamera(
            context = applicationContext,
            onCameraFrame = { ev ->
                val bmp = ev["bitmap"] as? Bitmap ?: return@VlkCamera
                lastCamBmp = bmp
                camW = (ev["width"] as? Number)?.toInt() ?: bmp.width
                camH = (ev["height"] as? Number)?.toInt() ?: bmp.height
                camFps = (ev["fps"] as? Number)?.toDouble() ?: 0.0
                camKbps = (ev["kbps"] as? Number)?.toDouble() ?: 0.0
                mainHandler.post {
                    if (peerCameraOn) stage?.peer?.frame(bmp)
                    if (fsMode == "cam") fsVideoView?.setBitmapFrame(bmp)
                }
            },
            onCameraState = { st ->
                val peer = st["peerCameraOn"] as? Boolean ?: false
                val self = st["selfCameraOn"] as? Boolean ?: false
                val front = st["facingFront"] as? Boolean ?: facingFront
                mainHandler.post {
                    peerCameraOn = peer
                    selfCameraOn = self
                    facingFront = front
                    if (!peer) {
                        lastCamBmp = null
                        stage?.peer?.frame(null)
                        if (fsMode == "cam") closeFullscreen()
                    }
                    if (!self) {
                        lastSelfBmp = null
                        stage?.me?.frame(null)
                    }
                    stage?.setSelfCamVisible(self)
                    stage?.peer?.setBadge(if (peer) "Cam On" else "Cam Off")
                    stage?.me?.setBadge(if (self) "Cam On" else "Cam Off")
                    updateDockButtons()
                }
            },
            onBanner = { lvl, msg -> mainHandler.post { showBanner(lvl, msg) } }
        )
        camera.onLocalFrame = { b ->
            mainHandler.post {
                if (selfCameraOn) {
                    lastSelfBmp = b
                    stage?.me?.frame(b)
                }
            }
        }

        p2pEngine = VlkP2pEngine(
            context = applicationContext,
            screenShare = screenShare,
            camera = camera,
            onBanner = { lvl, msg -> mainHandler.post { showBanner(lvl, msg) } },
            onSnapshot = { snap ->
                mainHandler.post {
                    val prev = p2pState()
                    p2pSnap = snap
                    val now = p2pState()
                    if (prev != "in_call" && now == "in_call") {
                        liveSessionStartMs = System.currentTimeMillis()
                    } else if (now == "idle" && !streamEngine.isRunning()) {
                        liveSessionStartMs = 0L
                        browsingCallInBackground = false
                        if (prev != "idle") {
                            VlkService.stop(this@MainActivity)
                            VlkRouting.clearCommunicationRoute(audioManager)
                            previousAudioMode?.let { try { audioManager.mode = it } catch (_: Exception) {} }
                            previousAudioMode = null
                        }
                    }
                    val activeNow = now != "idle"
                    if (activeNow != lastCallActiveRendered) {
                        lastCallActiveRendered = activeNow
                        swapCallSubView(activeNow)
                        updateChromeVisibility(animate = true)
                    }
                    updateLiveTelemetryViews(forceText = prev != now)
                }
            }
        )

        streamEngine = VlkStreamEngine(
            dspState = dspState,
            onBanner = { lvl, msg -> mainHandler.post { showBanner(lvl, msg) } },
            onSnapshot = { snap ->
                mainHandler.post {
                    val prev = streamSnap["state"] as? String ?: "disconnected"
                    streamSnap = snap
                    val now = snap["state"] as? String ?: "disconnected"
                    if (prev != "live" && now == "live" && p2pState() == "idle") {
                        liveSessionStartMs = System.currentTimeMillis()
                    } else if (now == "disconnected" && p2pState() == "idle") {
                        liveSessionStartMs = 0L
                        if (prev != "disconnected") VlkService.stop(this@MainActivity)
                    }
                    updateLiveTelemetryViews(forceText = prev != now)
                }
            }
        )

        discovery = VlkDiscovery(applicationContext) { peers ->
            mainHandler.post {
                discoveredPeers = peers
                renderDiscoveredPeers(callJoinPeersBox, compact = true)
                renderDiscoveredPeers(settingsPeersBox, compact = false)
            }
        }
    }

    private fun p2pState(): String = p2pSnap["state"] as? String ?: "idle"
    private fun streamState(): String = streamSnap["state"] as? String ?: "disconnected"
    private fun p2pPeerName(): String = (p2pSnap["peerName"] as? String)?.takeIf { it.isNotBlank() } ?: "Peer"
    private fun p2pRttMs(): Double = (p2pSnap["rttMs"] as? Number)?.toDouble() ?: 0.0

    private fun showBanner(level: String, message: String) {
        bannerLevel = level
        bannerMsg = message
        val ts = SimpleDateFormat("HH:mm:ss", Locale.US).format(Date())
        eventLog.addFirst("[$ts] $message")
        while (eventLog.size > 80) eventLog.removeLast()
        updateBannerView()
        studioLogTv?.text = if (eventLog.isEmpty()) "No events yet." else eventLog.joinToString("\n")
        mainHandler.removeCallbacks(bannerAutoHide)
        if (level != "error") mainHandler.postDelayed(bannerAutoHide, 4200L)
    }

    private fun clearBanner() {
        mainHandler.removeCallbacks(bannerAutoHide)
        bannerLevel = null
        bannerMsg = null
        updateBannerView()
    }

    private fun updateBannerView() {
        if (!::bannerBox.isInitialized) return
        val msg = bannerMsg
        if (msg.isNullOrBlank()) {
            if (bannerBox.visibility == View.VISIBLE) {
                bannerBox.animate().alpha(0f).setDuration(180L).withEndAction {
                    bannerBox.visibility = View.GONE
                    bannerBox.alpha = 1f
                }.start()
            }
            return
        }
        val (bg, stroke) = when (bannerLevel) {
            "success" -> palette.emeraldSoft to palette.emerald
            "warning" -> palette.amberSoft to palette.amber
            "error" -> palette.roseSoft to palette.rose
            else -> palette.accentSoft to palette.accent
        }
        bannerBox.background = glass(bg, 14f, stroke, isDark = palette.isDark, topSheen = false)
        bannerTv.text = msg
        bannerTv.setTextColor(palette.textPrimary)
        if (bannerBox.visibility != View.VISIBLE) {
            bannerBox.alpha = 0f
            bannerBox.translationY = -dp(8).toFloat()
            bannerBox.visibility = View.VISIBLE
            bannerBox.animate().alpha(1f).translationY(0f).setDuration(240L).setInterpolator(SPRING).start()
        }
    }

    // =========================================================================
    // SHELL & PERSISTENT SWIPEABLE PAGER
    // =========================================================================

    private fun buildShell() {
        val ctrl = WindowInsetsControllerCompat(window, window.decorView)
        ctrl.isAppearanceLightStatusBars = !palette.isDark
        ctrl.isAppearanceLightNavigationBars = !palette.isDark

        rootFrame = FrameLayout(this)
        backdropView = AmbientBackdropView(this, palette)
        rootFrame.addView(backdropView, FrameLayout.LayoutParams(-1, -1))

        contentColumn = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        ViewCompat.setOnApplyWindowInsetsListener(contentColumn) { v, insets ->
            val sys = insets.getInsets(WindowInsetsCompat.Type.systemBars())
            v.setPadding(sys.left, sys.top, sys.right, sys.bottom)
            insets
        }

        // Minimal top bar: compact live status pill (left) + Settings gear (right)
        val topBar = makeRow().apply {
            setPadding(dp(16), dp(10), dp(16), dp(4))
        }
        topBarView = topBar

        val statusPill = makeRow().apply {
            background = glass(
                if (palette.isDark) 0x16FFFFFF else 0xB8FFFFFF.toInt(),
                18f,
                palette.border,
                isDark = palette.isDark,
                strokeDp = 0.6f,
                topSheen = false
            )
            setPadding(dp(11), dp(7), dp(13), dp(7))
        }
        topStatusDot = StatusDotView(this)
        statusPill.addView(topStatusDot, LinearLayout.LayoutParams(dp(12), dp(12)))
        statusPill.addHGap(6)
        topStatusTv = makeText("Disconnected", palette.textMuted, 11.8f, bold = true).apply {
            maxLines = 1
            isSingleLine = true
            ellipsize = TextUtils.TruncateAt.END
        }
        statusPill.addView(topStatusTv, LinearLayout.LayoutParams(-2, -2))
        topBar.addView(statusPill, LinearLayout.LayoutParams(-2, -2))
        topBar.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))

        // Settings Gear button
        val gearBtn = FrameLayout(this).apply {
            background = glass(palette.surfaceBg, 20f, palette.border, isDark = palette.isDark, strokeDp = 0.6f, topSheen = false)
            contentDescription = "Settings"
            addView(DockGlyphView(context).apply {
                glyph = DockGlyph.GEAR
                tint = palette.textPrimary
                strokeScale = 0.86f
            }, FrameLayout.LayoutParams(dp(19), dp(19), Gravity.CENTER))
            setOnClickListener { openSettingsSheet() }
            pressable(scaleDown = 0.90f, haptic = true)
        }
        topBar.addView(gearBtn, LinearLayout.LayoutParams(dp(38), dp(38)))
        contentColumn.addView(topBar, LinearLayout.LayoutParams(-1, -2))

        // Return-to-Call pill shown when browsing Studio/Stream during a live call
        returnCallBar = makeRow().apply {
            visibility = View.GONE
            background = glass(palette.emeraldSoft, 14f, palette.emerald, isDark = palette.isDark, topSheen = false)
            setPadding(dp(12), dp(8), dp(12), dp(8))
            isClickable = true
            setOnClickListener {
                browsingCallInBackground = false
                goToPage(PAGE_CALL, animated = true)
                updateChromeVisibility(animate = true)
            }
            pressable()
        }
        val retDot = StatusDotView(this).apply { setState(palette.emerald, true) }
        returnCallBar.addView(retDot, LinearLayout.LayoutParams(dp(12), dp(12)))
        returnCallBar.addHGap(8)
        returnCallTv = makeText("Call live • Tap to return", palette.textPrimary, 12.2f, bold = true)
        returnCallBar.addView(returnCallTv, LinearLayout.LayoutParams(0, -2, 1f))
        returnCallBar.addView(DockGlyphView(this).apply {
            glyph = DockGlyph.CHEVRON_RIGHT
            tint = palette.emerald
        }, LinearLayout.LayoutParams(dp(16), dp(16)))
        contentColumn.addView(returnCallBar, LinearLayout.LayoutParams(-1, -2).apply {
            setMargins(dp(14), 0, dp(14), dp(6))
        })

        // Dismissible Glass Toast Banner
        bannerBox = makeRow().apply {
            visibility = View.GONE
            setPadding(dp(13), dp(9), dp(6), dp(9))
        }
        bannerTv = makeText("", palette.textPrimary, 12f, bold = true)
        bannerBox.addView(bannerTv, LinearLayout.LayoutParams(0, -2, 1f))
        val closeGlyph = FrameLayout(this).apply {
            addView(DockGlyphView(context).apply {
                glyph = DockGlyph.CLOSE
                tint = palette.textMuted
            }, FrameLayout.LayoutParams(dp(14), dp(14), Gravity.CENTER))
            setOnClickListener { clearBanner() }
        }
        bannerBox.addView(closeGlyph, LinearLayout.LayoutParams(dp(34), dp(30)))
        contentColumn.addView(bannerBox, LinearLayout.LayoutParams(-1, -2).apply {
            setMargins(dp(14), 0, dp(14), dp(6))
        })

        // Persistent 3-page iOS-style SwipePager
        pager = SwipePager(
            this,
            onPosition = { pos ->
                if (::navBar.isInitialized) navBar.setPosition(pos)
            },
            onSettled = { idx ->
                activePage = idx
                if (idx == PAGE_STUDIO) refreshDeviceLabels()
                if (idx == PAGE_CALL && p2pState() != "idle") {
                    browsingCallInBackground = false
                    updateChromeVisibility(animate = true)
                }
            }
        )

        // Page 0: Stream
        streamPageContainer = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(10), dp(16), dp(96))
        }
        val streamScroll = ScrollView(this).apply {
            isFillViewport = true
            isVerticalScrollBarEnabled = false
            clipToPadding = false
            addView(streamPageContainer, ViewGroup.LayoutParams(-1, -2))
        }
        buildStreamPage()
        pager.addView(streamScroll)

        // Page 1: Studio
        studioPageContainer = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(10), dp(16), dp(96))
        }
        val studioScroll = ScrollView(this).apply {
            isFillViewport = true
            isVerticalScrollBarEnabled = false
            clipToPadding = false
            addView(studioPageContainer, ViewGroup.LayoutParams(-1, -2))
        }
        buildStudioPage()
        pager.addView(studioScroll)

        // Page 2: Call (Setup / Active stage)
        callPageHost = FrameLayout(this)
        buildCallSetupView()
        lastCallActiveRendered = p2pState() != "idle"
        if (lastCallActiveRendered) buildCallActiveView()
        pager.addView(callPageHost)

        // Overlay pager + floating liquid-glass bottom nav pill
        val stageOverlay = FrameLayout(this)
        stageOverlay.addView(pager, FrameLayout.LayoutParams(-1, -1))

        navBarHolder = FrameLayout(this).apply {
            setPadding(dp(18), 0, dp(18), dp(12))
        }
        navBar = SlidingPill(
            this,
            palette,
            items = listOf(
                "Stream" to DockGlyph.WAVE,
                "Studio" to DockGlyph.SLIDERS,
                "Call" to DockGlyph.PHONE
            ),
            initial = activePage,
            linked = true,
            floatingDock = true
        ) { target ->
            if (target == PAGE_CALL && p2pState() != "idle") browsingCallInBackground = false
            goToPage(target, animated = true)
        }
        navBarHolder.addView(navBar, FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM))
        stageOverlay.addView(navBarHolder, FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM))

        contentColumn.addView(stageOverlay, LinearLayout.LayoutParams(-1, 0, 1f))
        rootFrame.addView(contentColumn, FrameLayout.LayoutParams(-1, -1))
        setContentView(rootFrame)

        pager.setPageImmediate(activePage)
        navBar.setPosition(activePage.toFloat(), emitHaptic = false)
        swapCallSubView(lastCallActiveRendered)
        updateBannerView()
        backdropView.setAnimating(true)
    }

    private fun goToPage(index: Int, animated: Boolean) {
        activePage = index.coerceIn(0, 2)
        if (animated) {
            pager.animateTo(activePage)
        } else {
            pager.setPageImmediate(activePage)
            navBar.setPosition(activePage.toFloat(), emitHaptic = false)
        }
        updateChromeVisibility(animate = animated)
    }

    private fun updateChromeVisibility(animate: Boolean) {
        val fullCallStage = p2pState() != "idle" && activePage == PAGE_CALL && !browsingCallInBackground
        pager.swipeEnabled = !fullCallStage

        val showTopAndNav = !fullCallStage
        if (animate) {
            if (showTopAndNav) {
                topBarView.visibility = View.VISIBLE
                navBarHolder.visibility = View.VISIBLE
                topBarView.animate().alpha(1f).translationY(0f).setDuration(240L).setInterpolator(SPRING).start()
                navBarHolder.animate().alpha(1f).translationY(0f).setDuration(280L).setInterpolator(SPRING).start()
            } else {
                topBarView.animate().alpha(0f).translationY(-dp(24).toFloat()).setDuration(180L).withEndAction {
                    if (p2pState() != "idle" && activePage == PAGE_CALL && !browsingCallInBackground) topBarView.visibility = View.GONE
                }.start()
                navBarHolder.animate().alpha(0f).translationY(dp(64).toFloat()).setDuration(180L).withEndAction {
                    if (p2pState() != "idle" && activePage == PAGE_CALL && !browsingCallInBackground) navBarHolder.visibility = View.GONE
                }.start()
            }
        } else {
            topBarView.visibility = if (showTopAndNav) View.VISIBLE else View.GONE
            topBarView.alpha = if (showTopAndNav) 1f else 0f
            topBarView.translationY = 0f
            navBarHolder.visibility = if (showTopAndNav) View.VISIBLE else View.GONE
            navBarHolder.alpha = if (showTopAndNav) 1f else 0f
            navBarHolder.translationY = 0f
        }

        val showReturnBar = p2pState() != "idle" && (activePage != PAGE_CALL || browsingCallInBackground)
        returnCallBar.visibility = if (showReturnBar) View.VISIBLE else View.GONE
    }

    // =========================================================================
    // PAGE 0: STREAM (Real live status + invite auto-parse)
    // =========================================================================

    private fun buildStreamPage() {
        streamPageContainer.removeAllViews()

        streamPageContainer.addView(makeText("Audio Stream", palette.textPrimary, 26f, bold = true))
        streamPageContainer.addView(makeText("Low-latency encrypted 48 kHz PCM16 bridge", palette.textMuted, 12.2f))
        streamPageContainer.addGap(12)

        // Hero live status card
        val hero = makeCard(palette, 16, 22)
        val statusRow = makeRow()
        streamHeroDot = StatusDotView(this)
        statusRow.addView(streamHeroDot, LinearLayout.LayoutParams(dp(16), dp(16)))
        statusRow.addHGap(8)
        val statusCol = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        streamHeroTitleTv = makeText("Disconnected", palette.textPrimary, 16f, bold = true)
        statusCol.addView(streamHeroTitleTv)
        streamHeroSubTv = makeText("Ready to connect on UDP:$streamPort", palette.textMuted, 11.8f)
        statusCol.addView(streamHeroSubTv)
        statusRow.addView(statusCol, LinearLayout.LayoutParams(0, -2, 1f))
        hero.addView(statusRow)
        streamHeroFpTv = makeText("", palette.emerald, 10.8f, mono = true).apply {
            visibility = View.GONE
            setPadding(0, dp(6), 0, 0)
        }
        hero.addView(streamHeroFpTv)
        hero.addGap(10)
        streamHeroMeter = MeterBarView(this, palette)
        hero.addView(streamHeroMeter, LinearLayout.LayoutParams(-1, dp(7)))
        streamPageContainer.addView(hero)
        streamPageContainer.addGap(12)

        // Role switch pill
        streamPageContainer.addView(
            SlidingPill(this, palette, listOf("Send Mic → PC" to null, "Listen ← PC" to null), if (streamRoleHost) 0 else 1) {
                streamRoleHost = it == 0
                streamRoleHintTv?.text = if (streamRoleHost) {
                    "Stream your phone microphone to voicelink.exe"
                } else {
                    "Listen to PC audio routed to this phone"
                }
            }
        )
        streamPageContainer.addGap(12)

        // Config card
        val cfg = makeCard(palette, 16, 22)
        streamRoleHintTv = makeText(
            if (streamRoleHost) "Stream your phone microphone to voicelink.exe" else "Listen to PC audio routed to this phone",
            palette.textMuted,
            11.8f
        )
        cfg.addView(streamRoleHintTv)
        cfg.addGap(12)

        cfg.addView(makeText("TARGET IP OR INVITE LINK", palette.textMuted, 10.5f, bold = true))
        cfg.addGap(5)
        val addrRow = makeRow()
        val hostIn = makeInput(palette, "192.168.1.100 or voicelink://...", streamTargetHost, mono = true)
        streamHostInput = hostIn
        hostIn.addTextChangedListener(simpleWatcher { raw ->
            if (isRewritingStreamHost) return@simpleWatcher
            if (maybeApplyInviteToStream(raw, silentIfInvalid = true)) return@simpleWatcher
            streamTargetHost = raw.trim()
            savePrefs()
        })
        addrRow.addView(hostIn, LinearLayout.LayoutParams(0, -2, 1f))
        addrRow.addHGap(8)
        addrRow.addView(iconChipButton(DockGlyph.PASTE, "Paste") {
            val clip = readClipboard()
            if (!maybeApplyInviteToStream(clip, silentIfInvalid = false)) {
                val bare = clip.trim()
                if (bare.isNotEmpty() && !bare.contains(" ")) {
                    isRewritingStreamHost = true
                    hostIn.setText(bare)
                    hostIn.setSelection(bare.length)
                    streamTargetHost = bare
                    isRewritingStreamHost = false
                    savePrefs()
                    showBanner("success", "Pasted address: $bare")
                } else {
                    showBanner("warning", "Clipboard has no invite link or IP.")
                }
            }
        })
        cfg.addView(addrRow)
        cfg.addGap(10)

        cfg.addView(makeText("UDP PORT", palette.textMuted, 10.5f, bold = true))
        cfg.addGap(5)
        val portIn = makeInput(palette, "48000", streamPort.toString(), numeric = true, mono = true)
        streamPortInput = portIn
        portIn.addTextChangedListener(simpleWatcher { s ->
            if (isRewritingStreamHost) return@simpleWatcher
            s.toIntOrNull()?.takeIf { it in 1..65535 }?.let {
                streamPort = it
                savePrefs()
                if (streamState() == "disconnected") streamHeroSubTv?.text = "Ready to connect on UDP:$streamPort"
            }
        })
        cfg.addView(portIn, LinearLayout.LayoutParams(-1, -2))
        cfg.addGap(10)

        cfg.addView(makeText("SESSION PASSPHRASE", palette.textMuted, 10.5f, bold = true))
        cfg.addGap(5)
        val pwRow = makeRow()
        val pwIn = makeInput(palette, "Shared passphrase...", streamSecret, password = !showStreamSecret, mono = true)
        streamSecretInput = pwIn
        pwIn.addTextChangedListener(simpleWatcher {
            streamSecret = it
            savePrefs()
        })
        pwRow.addView(pwIn, LinearLayout.LayoutParams(0, -2, 1f))
        pwRow.addHGap(6)
        val toggleTv = makeButton(if (showStreamSecret) "Hide" else "Show", palette.surfaceBg, palette.textSecondary, 0, 12, 11, 10, 11.5f, isDark = palette.isDark) {
            showStreamSecret = !showStreamSecret
            toggleSecretVisibility(streamSecretInput, showStreamSecret, streamToggleSecretTv)
        }
        streamToggleSecretTv = toggleTv
        pwRow.addView(toggleTv)
        pwRow.addHGap(6)
        pwRow.addView(makeButton("Gen", palette.surfaceBg, palette.accent, 0, 12, 12, 10, 11.5f, isDark = palette.isDark) {
            streamSecret = generatePassphrase()
            showStreamSecret = true
            streamSecretInput?.setText(streamSecret)
            toggleSecretVisibility(streamSecretInput, true, streamToggleSecretTv)
            savePrefs()
        })
        cfg.addView(pwRow)
        cfg.addGap(8)
        cfg.addDivider(palette, 2)
        cfg.addView(makeToggleRow(palette, "Remember passphrase", "Stored only on this device", streamRemember) {
            streamRemember = it
            savePrefs()
        }.first)
        streamPageContainer.addView(cfg)
        streamPageContainer.addGap(14)

        val btn = makeButton(
            "Start Encrypted Stream",
            palette.accentSoft,
            if (palette.isDark) Color.WHITE else palette.accent,
            palette.accent,
            22,
            18,
            14,
            14.5f,
            isDark = palette.isDark
        ) {
            toggleStreamAction()
        }
        streamActionBtn = btn
        streamPageContainer.addView(btn, LinearLayout.LayoutParams(-1, -2))
    }

    private fun maybeApplyInviteToStream(raw: String, silentIfInvalid: Boolean): Boolean {
        val hasHint = raw.contains("voicelink://", ignoreCase = true) ||
            Regex("^\\s*([\\d.]+|\\[[0-9a-fA-F:]+\\]):\\d{2,5}\\s*$").matches(raw)
        if (!hasHint && silentIfInvalid) return false
        val parsed = VlkLocalNet.parseInvite(raw) ?: run {
            if (!silentIfInvalid) showBanner("warning", "No valid invite link found.")
            return false
        }
        isRewritingStreamHost = true
        streamTargetHost = parsed.host
        streamHostInput?.setText(parsed.host)
        streamHostInput?.setSelection(parsed.host.length)
        parsed.port?.let {
            streamPort = it
            streamPortInput?.setText(it.toString())
        }
        isRewritingStreamHost = false
        savePrefs()
        showBanner("success", "Invite parsed • ${parsed.host} • UDP $streamPort")
        return true
    }

    private fun toggleStreamAction() {
        val cur = streamState()
        if (cur != "disconnected" || streamEngine.isRunning()) {
            streamEngine.stop()
            if (p2pState() == "idle") VlkService.stop(this)
            updateLiveTelemetryViews(forceText = true)
            return
        }
        ensureMicAndRun {
            if (streamSecret.trim().length < 4) {
                showBanner("error", "Enter a stream passphrase (at least 4 characters).")
                return@ensureMicAndRun
            }
            if (streamRoleHost && streamTargetHost.trim().isEmpty()) {
                showBanner("error", "Enter your PC IP address or paste an invite link.")
                return@ensureMicAndRun
            }
            VlkService.start(this, "Encrypted audio stream starting…", withProjection = false)
            streamEngine.start(
                mode = if (streamRoleHost) "host" else "client",
                targetHost = streamTargetHost.trim(),
                port = streamPort,
                password = streamSecret,
                ipPreference = "auto",
                sampleRate = 48000,
                stereo = false,
                frameSamples = 480,
                codec = "pcm16",
                jitterTarget = 3,
                monitorEnabled = dspState.monitorEnabled.get()
            )
            updateLiveTelemetryViews(forceText = true)
        }
    }

    // =========================================================================
    // PAGE 1: STUDIO (100% Vertical, Live Activity, Audio Devices, FX, Stats)
    // =========================================================================

    private fun buildStudioPage() {
        studioPageContainer.removeAllViews()
        studioFxPresetButtons.clear()

        studioPageContainer.addView(makeText("Studio", palette.textPrimary, 26f, bold = true))
        studioPageContainer.addView(makeText("Live mixer, audio devices, DSP chain & diagnostics", palette.textMuted, 12.2f))
        studioPageContainer.addGap(12)

        // 1. LIVE SIGNAL ACTIVITY (Hero card)
        val liveCard = makeCard(palette, 16, 22)
        val liveHdr = makeRow()
        liveHdr.addView(makeText("LIVE SIGNAL ACTIVITY", palette.textMuted, 10.5f, bold = true), LinearLayout.LayoutParams(0, -2, 1f))
        liveHdr.addView(statusBadge("48 kHz • PCM16", palette.surfaceBg, palette.textSecondary))
        liveCard.addView(liveHdr)
        liveCard.addGap(10)

        studioScopeView = WaveformScopeView(this, palette)
        liveCard.addView(studioScopeView, LinearLayout.LayoutParams(-1, dp(72)))
        liveCard.addGap(10)

        // Live IN / TX / OUT bars
        fun addMeterRow(label: String): MeterBarView {
            val r = makeRow()
            r.addView(makeText(label, palette.textMuted, 10.5f, bold = true, mono = true), LinearLayout.LayoutParams(dp(34), -2))
            val m = MeterBarView(this, palette)
            r.addView(m, LinearLayout.LayoutParams(0, dp(8), 1f))
            liveCard.addView(r, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(6) })
            return m
        }
        studioInMeter = addMeterRow("IN")
        studioTxMeter = addMeterRow("TX")
        studioOutMeter = addMeterRow("OUT")

        val badgesRow = makeRow()
        studioGateBadge = statusBadge("GATE OPEN", palette.emeraldSoft, palette.emerald)
        studioGrBadge = statusBadge("GR 0.0 dB", palette.surfaceBg, palette.textSecondary)
        studioClipBadge = statusBadge("CLIP", palette.roseSoft, palette.rose).apply { visibility = View.GONE }
        badgesRow.addView(studioGateBadge)
        badgesRow.addHGap(6)
        badgesRow.addView(studioGrBadge)
        badgesRow.addHGap(6)
        badgesRow.addView(studioClipBadge)
        liveCard.addView(badgesRow)
        studioPageContainer.addView(liveCard)
        studioPageContainer.addGap(12)

        // 2. AUDIO DEVICES (Input & Output Routing)
        val devCard = makeCard(palette, 16, 22)
        val devHdr = makeRow()
        devHdr.addView(makeText("AUDIO DEVICES", palette.textMuted, 10.5f, bold = true), LinearLayout.LayoutParams(0, -2, 1f))
        studioPingBtn = makeButton("Test Ping", palette.surfaceBg, palette.accent, 0, 12, 11, 6, 11f, isDark = palette.isDark) {
            runOutputTestPing()
        }
        devHdr.addView(studioPingBtn)
        devCard.addView(devHdr)
        devCard.addGap(8)

        val (inRow, inTitle, inSub) = makeDevicePickerRow(DockGlyph.MIC, "Input Microphone") {
            openDevicePickerSheet(isInput = true)
        }
        studioInputDevTv = inTitle
        studioInputDevSubTv = inSub
        devCard.addView(inRow)
        devCard.addDivider(palette, 2)
        val (outRow, outTitle, outSub) = makeDevicePickerRow(DockGlyph.SPEAKER, "Output Device") {
            openDevicePickerSheet(isInput = false)
        }
        studioOutputDevTv = outTitle
        studioOutputDevSubTv = outSub
        devCard.addView(outRow)
        studioPageContainer.addView(devCard)
        studioPageContainer.addGap(12)

        // 3. MIXER & MONITORING (All vertical!)
        val mixerCard = makeCard(palette, 16, 22)
        mixerCard.addView(makeText("MIXER & LEVELS", palette.textMuted, 10.5f, bold = true))
        mixerCard.addGap(8)
        mixerCard.addView(makeSliderRow(palette, "Input Gain", 200, (dspState.inputGain * 100).toInt(), { "$it%" }) {
            dspState.inputGain = it / 100f
        }.first)
        mixerCard.addGap(4)
        mixerCard.addView(makeSliderRow(palette, "Transmit (TX) Gain", 200, (dspState.txGain * 100).toInt(), { "$it%" }) {
            dspState.txGain = it / 100f
        }.first)
        mixerCard.addGap(4)
        mixerCard.addView(makeSliderRow(palette, "Output / Peer Volume", 200, (p2pPeerVol * 100).toInt(), { "$it%" }) {
            val v = it / 100f
            dspState.outputGain = v
            p2pPeerVol = v
            p2pEngine.peerVolume = v
            savePrefs()
        }.first)
        mixerCard.addDivider(palette, 4)

        val (muteRow, muteSw) = makeToggleRow(palette, "Master Mute", "Silence outgoing mic audio", p2pMuted || dspState.muted.get()) { on ->
            p2pMuted = on
            p2pEngine.muted = on
            dspState.muted.set(on)
            updateDockButtons()
            refreshNotification()
        }
        studioMuteSw = muteSw
        mixerCard.addView(muteRow)

        val (deafRow, deafSw) = makeToggleRow(palette, "Deafen", "Mute incoming audio playback", p2pDeafened) { on ->
            p2pDeafened = on
            p2pEngine.deafened = on
            dspState.outputMuted.set(on)
        }
        studioDeafenSw = deafSw
        mixerCard.addView(deafRow)

        val (monRow, monSw) = makeToggleRow(palette, "Monitor Self", "Hear processed voice during stream", dspState.monitorEnabled.get()) { on ->
            dspState.monitorEnabled.set(on)
        }
        studioMonitorSw = monSw
        mixerCard.addView(monRow)

        val (pttRow, pttSw) = makeToggleRow(palette, "Push-to-Talk", "Transmit only while holding button", p2pPttMode) { on ->
            p2pPttMode = on
            p2pEngine.pttMode = on
            dspState.pttEnabled.set(on)
            studioPttPad?.visibility = if (on) View.VISIBLE else View.GONE
            activePttPad?.visibility = if (on) View.VISIBLE else View.GONE
            savePrefs()
        }
        studioPttSw = pttSw
        mixerCard.addView(pttRow)

        val pttPad = makeButton("HOLD TO TALK", palette.surfaceBg, palette.textPrimary, palette.border, 16, 14, 13, 12.5f, isDark = palette.isDark) {}
        pttPad.tag = NO_SWIPE
        pttPad.visibility = if (p2pPttMode) View.VISIBLE else View.GONE
        attachPttHandler(pttPad)
        studioPttPad = pttPad
        mixerCard.addView(pttPad, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(6) })

        mixerCard.addDivider(palette, 6)
        val mcRow = makeRow()
        studioMicCheckBtn = makeButton(if (micTestStop != null) "Stop Mic Check" else "Mic Check", palette.surfaceBg, palette.textPrimary, 0, 12, 12, 8, 12f, isDark = palette.isDark) {
            toggleMicTest()
        }
        mcRow.addView(studioMicCheckBtn, LinearLayout.LayoutParams(0, -2, 1f))
        mcRow.addHGap(8)
        mcRow.addView(makeButton("Loopback", palette.surfaceBg, palette.accent, 0, 12, 12, 8, 12f, isDark = palette.isDark) {
            micLoopback = !micLoopback
            refreshMicTestUi()
            if (micTestStop != null) {
                stopMicTest()
                toggleMicTest()
            } else {
                showBanner("info", "Loopback ${if (micLoopback) "ON" else "OFF"}")
            }
        })
        mixerCard.addView(mcRow)
        mixerCard.addGap(8)
        studioMicMeter = MeterBarView(this, palette)
        mixerCard.addView(studioMicMeter, LinearLayout.LayoutParams(-1, dp(7)))
        studioPageContainer.addView(mixerCard)
        studioPageContainer.addGap(12)

        // 4. VOICE FX DSP (Presets + vertical toggles + fine sliders)
        val fxCard = makeCard(palette, 16, 22)
        fxCard.addView(makeText("VOICE FX & DSP", palette.textMuted, 10.5f, bold = true))
        fxCard.addGap(8)
        val presetRow = makeRow()
        listOf("Flat", "Clean", "Broadcast", "Crisp").forEachIndexed { idx, name ->
            val btn = makeButton(name, palette.surfaceBg, palette.textSecondary, 0, 12, 8, 7, 11.5f, isDark = palette.isDark) {
                applyFxPreset(name)
            }
            studioFxPresetButtons[name] = btn
            presetRow.addView(btn, LinearLayout.LayoutParams(0, -2, 1f).apply {
                if (idx > 0) marginStart = dp(6)
            })
        }
        fxCard.addView(presetRow)
        fxCard.addGap(8)

        // HPF + Cutoff
        val hpfDetails = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            visibility = if (dspState.hpfEnabled) View.VISIBLE else View.GONE
        }
        val (hpfRow, hpfSw) = makeToggleRow(palette, "High-Pass Filter", "Cuts desk rumble & AC hum", dspState.hpfEnabled) { on ->
            dspState.hpfEnabled = on
            p2pHpf = on
            p2pEngine.hpfEnabled = on
            hpfDetails.visibility = if (on) View.VISIBLE else View.GONE
            savePrefs()
        }
        studioHpfSw = hpfSw
        fxCard.addView(hpfRow)
        val (hpfSRow, hpfSeek, _) = makeSliderRow(palette, "Cutoff Frequency", 90, (dspState.hpfCutoffHz - 60f).toInt().coerceIn(0, 90), { "${it + 60} Hz" }) {
            dspState.hpfCutoffHz = (it + 60).toFloat()
        }
        studioHpfSeek = hpfSeek
        hpfDetails.addView(hpfSRow)
        fxCard.addView(hpfDetails)
        fxCard.addDivider(palette, 2)

        // Noise Gate + Threshold
        val gateDetails = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            visibility = if (dspState.gateEnabled) View.VISIBLE else View.GONE
        }
        val (gateRow, gateSw) = makeToggleRow(palette, "Noise Gate", "Silences quiet room noise", dspState.gateEnabled) { on ->
            dspState.gateEnabled = on
            p2pGate = on
            p2pEngine.gateEnabled = on
            gateDetails.visibility = if (on) View.VISIBLE else View.GONE
            savePrefs()
        }
        studioGateSw = gateSw
        fxCard.addView(gateRow)
        val (gateSRow, gateSeek, _) = makeSliderRow(palette, "Gate Threshold", 50, (dspState.gateThresholdDb + 70f).toInt().coerceIn(0, 50), { "${it - 70} dB" }) {
            dspState.gateThresholdDb = (it - 70).toFloat()
        }
        studioGateSeek = gateSeek
        gateDetails.addView(gateSRow)
        fxCard.addView(gateDetails)
        fxCard.addDivider(palette, 2)

        // 3-Band EQ
        val eqDetails = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            visibility = if (dspState.eqEnabled) View.VISIBLE else View.GONE
        }
        val (eqRow, eqSw) = makeToggleRow(palette, "3-Band Voice EQ", "Shape warmth, presence & air", dspState.eqEnabled) { on ->
            dspState.eqEnabled = on
            eqDetails.visibility = if (on) View.VISIBLE else View.GONE
        }
        studioEqSw = eqSw
        fxCard.addView(eqRow)
        val (lRow, lSeek, _) = makeSliderRow(palette, "Low (Warmth)", 24, (dspState.eqLowDb + 12f).toInt().coerceIn(0, 24), { fmtDb(it - 12) }) { dspState.eqLowDb = (it - 12).toFloat() }
        val (mRow, mSeek, _) = makeSliderRow(palette, "Mid (Presence)", 24, (dspState.eqMidDb + 12f).toInt().coerceIn(0, 24), { fmtDb(it - 12) }) { dspState.eqMidDb = (it - 12).toFloat() }
        val (hRow, hSeek, _) = makeSliderRow(palette, "High (Air)", 24, (dspState.eqHighDb + 12f).toInt().coerceIn(0, 24), { fmtDb(it - 12) }) { dspState.eqHighDb = (it - 12).toFloat() }
        studioEqLowSeek = lSeek; studioEqMidSeek = mSeek; studioEqHighSeek = hSeek
        eqDetails.addView(lRow); eqDetails.addView(mRow); eqDetails.addView(hRow)
        fxCard.addView(eqDetails)
        fxCard.addDivider(palette, 2)

        // Compressor
        val compDetails = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            visibility = if (dspState.compEnabled) View.VISIBLE else View.GONE
        }
        val (compRow, compSw) = makeToggleRow(palette, "Voice Compressor", "Evens out loud and quiet speech", dspState.compEnabled) { on ->
            dspState.compEnabled = on
            compDetails.visibility = if (on) View.VISIBLE else View.GONE
        }
        studioCompSw = compSw
        fxCard.addView(compRow)
        val (ctRow, ctSeek, _) = makeSliderRow(palette, "Threshold", 36, (dspState.compThresholdDb + 42f).toInt().coerceIn(0, 36), { "${it - 42} dB" }) { dspState.compThresholdDb = (it - 42).toFloat() }
        val (crRow, crSeek, _) = makeSliderRow(palette, "Ratio", 9, (dspState.compRatio - 1f).toInt().coerceIn(0, 9), { "${it + 1}:1" }) { dspState.compRatio = (it + 1).toFloat() }
        val (cmRow, cmSeek, _) = makeSliderRow(palette, "Makeup Gain", 12, dspState.compMakeupDb.toInt().coerceIn(0, 12), { "+$it dB" }) { dspState.compMakeupDb = it.toFloat() }
        studioCompThreshSeek = ctSeek; studioCompRatioSeek = crSeek; studioCompMakeupSeek = cmSeek
        compDetails.addView(ctRow); compDetails.addView(crRow); compDetails.addView(cmRow)
        fxCard.addView(compDetails)
        fxCard.addDivider(palette, 2)

        val (limRow, limSw) = makeToggleRow(palette, "Soft Limiter (tanh)", "Prevents digital clipping", dspState.limiterEnabled) { on ->
            dspState.limiterEnabled = on
            p2pAgc = on
            p2pEngine.agcLimiterEnabled = on
            savePrefs()
        }
        studioLimiterSw = limSw
        fxCard.addView(limRow)
        highlightPresetButtons()
        studioPageContainer.addView(fxCard)
        studioPageContainer.addGap(12)

        // 5. CALL TUNING
        val tuneCard = makeCard(palette, 16, 22)
        tuneCard.addView(makeText("CALL TUNING", palette.textMuted, 10.5f, bold = true))
        tuneCard.addGap(6)
        tuneCard.addView(makeToggleRow(palette, "Call Sound Cues", "Subtle chime on join, mute & deafen", p2pCallSounds) { on ->
            p2pCallSounds = on
            p2pEngine.callSoundsEnabled = on
            savePrefs()
        }.first)
        tuneCard.addDivider(palette, 2)
        tuneCard.addView(makeToggleRow(palette, "Auto Voice Detection", "Dynamic speaking indicator & gate", p2pVadAuto) { on ->
            p2pVadAuto = on
            p2pEngine.vadAuto = on
            savePrefs()
        }.first)
        tuneCard.addView(makeSliderRow(palette, "VAD Threshold", 40, (p2pVadThreshDb + 60f).toInt().coerceIn(0, 40), { "${it - 60} dB" }) {
            p2pVadThreshDb = (it - 60).toFloat()
            p2pEngine.vadThresholdDb = p2pVadThreshDb
            savePrefs()
        }.first)
        studioPageContainer.addView(tuneCard)
        studioPageContainer.addGap(12)

        // 6. STATS & DIAGNOSTICS (Strictly in Studio, NOT Settings!)
        val statsCard = makeCard(palette, 16, 22)
        statsCard.addView(makeText("LIVE LATENCY", palette.textMuted, 10.5f, bold = true))
        statsCard.addGap(4)
        studioLatencySummaryTv = makeText("Avg 0.0 ms • Max 0.0 ms • Buffer 20 ms", palette.textPrimary, 12f, bold = true, mono = true)
        statsCard.addView(studioLatencySummaryTv)
        statsCard.addGap(8)
        val g = LatencyGraphView(this, palette)
        rttRing.forEach { g.pushSample(it) }
        studioLatencyGraph = g
        statsCard.addView(g, LinearLayout.LayoutParams(-1, dp(122)))
        statsCard.addDivider(palette, 10)
        statsCard.addView(makeText("TELEMETRY", palette.textMuted, 10.5f, bold = true))
        statsCard.addGap(6)
        studioStatsTv = makeText("", palette.textSecondary, 11.6f, mono = true)
        statsCard.addView(studioStatsTv)
        studioPageContainer.addView(statsCard)
        studioPageContainer.addGap(12)

        val logCard = makeCard(palette, 16, 22)
        val logHdr = makeRow()
        logHdr.addView(makeText("EVENT & SECURITY LOG", palette.textMuted, 10.5f, bold = true), LinearLayout.LayoutParams(0, -2, 1f))
        logHdr.addView(makeButton("Clear", palette.surfaceBg, palette.textMuted, 0, 10, 10, 5, 11f, isDark = palette.isDark) {
            eventLog.clear()
            studioLogTv?.text = "No events yet."
        })
        logCard.addView(logHdr)
        logCard.addGap(8)
        studioLogTv = makeText(if (eventLog.isEmpty()) "No events yet." else eventLog.joinToString("\n"), palette.textSecondary, 11f, mono = true)
        logCard.addView(studioLogTv)
        studioPageContainer.addView(logCard)

        refreshDeviceLabels()
    }

    private fun applyFxPreset(name: String) {
        activePreset = name
        when (name) {
            "Flat" -> {
                dspState.hpfEnabled = false; dspState.gateEnabled = false; dspState.eqEnabled = false
                dspState.compEnabled = false; dspState.limiterEnabled = true
                dspState.eqLowDb = 0f; dspState.eqMidDb = 0f; dspState.eqHighDb = 0f
            }
            "Clean" -> {
                dspState.hpfEnabled = true; dspState.hpfCutoffHz = 85f
                dspState.gateEnabled = true; dspState.gateThresholdDb = -46f
                dspState.eqEnabled = false; dspState.compEnabled = false; dspState.limiterEnabled = true
            }
            "Broadcast" -> {
                dspState.hpfEnabled = true; dspState.hpfCutoffHz = 80f
                dspState.gateEnabled = true; dspState.gateThresholdDb = -48f
                dspState.eqEnabled = true; dspState.eqLowDb = 2f; dspState.eqMidDb = 3f; dspState.eqHighDb = 2f
                dspState.compEnabled = true; dspState.compThresholdDb = -20f; dspState.compRatio = 3f; dspState.compMakeupDb = 3f
                dspState.limiterEnabled = true
            }
            "Crisp" -> {
                dspState.hpfEnabled = true; dspState.hpfCutoffHz = 100f
                dspState.gateEnabled = true; dspState.gateThresholdDb = -44f
                dspState.eqEnabled = true; dspState.eqLowDb = -1f; dspState.eqMidDb = 4f; dspState.eqHighDb = 4f
                dspState.compEnabled = true; dspState.compThresholdDb = -18f; dspState.compRatio = 4f; dspState.compMakeupDb = 2f
                dspState.limiterEnabled = true
            }
        }
        p2pHpf = dspState.hpfEnabled; p2pEngine.hpfEnabled = p2pHpf
        p2pGate = dspState.gateEnabled; p2pEngine.gateEnabled = p2pGate
        p2pAgc = dspState.limiterEnabled; p2pEngine.agcLimiterEnabled = p2pAgc
        studioHpfSw?.setChecked(dspState.hpfEnabled, animate = true, notify = true)
        studioGateSw?.setChecked(dspState.gateEnabled, animate = true, notify = true)
        studioEqSw?.setChecked(dspState.eqEnabled, animate = true, notify = true)
        studioCompSw?.setChecked(dspState.compEnabled, animate = true, notify = true)
        studioLimiterSw?.setChecked(dspState.limiterEnabled, animate = true, notify = true)
        studioHpfSeek?.progress = (dspState.hpfCutoffHz - 60f).toInt().coerceIn(0, 90)
        studioGateSeek?.progress = (dspState.gateThresholdDb + 70f).toInt().coerceIn(0, 50)
        studioEqLowSeek?.progress = (dspState.eqLowDb + 12f).toInt().coerceIn(0, 24)
        studioEqMidSeek?.progress = (dspState.eqMidDb + 12f).toInt().coerceIn(0, 24)
        studioEqHighSeek?.progress = (dspState.eqHighDb + 12f).toInt().coerceIn(0, 24)
        studioCompThreshSeek?.progress = (dspState.compThresholdDb + 42f).toInt().coerceIn(0, 36)
        studioCompRatioSeek?.progress = (dspState.compRatio - 1f).toInt().coerceIn(0, 9)
        studioCompMakeupSeek?.progress = dspState.compMakeupDb.toInt().coerceIn(0, 12)
        highlightPresetButtons()
        savePrefs()
        showBanner("success", "Preset applied: $name")
    }

    private fun highlightPresetButtons() {
        studioFxPresetButtons.forEach { (name, tv) ->
            val sel = name == activePreset
            tv.background = glass(
                if (sel) palette.accentSoft else palette.surfaceBg,
                12f,
                if (sel) withAlpha(palette.accent, 0x6E) else 0,
                isDark = palette.isDark,
                strokeDp = 0.7f,
                topSheen = false
            )
            tv.setTextColor(if (sel) palette.accent else palette.textSecondary)
        }
    }

    private fun makeDevicePickerRow(
        glyph: DockGlyph,
        caption: String,
        onClick: () -> Unit
    ): Triple<LinearLayout, TextView, TextView> {
        val row = makeRow().apply {
            setPadding(0, dp(8), 0, dp(8))
            isClickable = true
            isFocusable = true
            setOnClickListener { onClick() }
            pressable(scaleDown = 0.98f, haptic = true)
        }
        val iconBox = FrameLayout(this).apply {
            background = glass(palette.accentSoft, 12f, withAlpha(palette.accent, 0x55), isDark = palette.isDark, topSheen = false)
            addView(DockGlyphView(context).apply {
                this.glyph = glyph
                tint = palette.accent
            }, FrameLayout.LayoutParams(dp(18), dp(18), Gravity.CENTER))
        }
        row.addView(iconBox, LinearLayout.LayoutParams(dp(38), dp(38)))
        row.addHGap(12)
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        col.addView(makeText(caption, palette.textMuted, 10.8f, bold = true))
        val titleTv = makeText("System Default", palette.textPrimary, 13.8f, bold = true)
        val subTv = makeText("Follow active route", palette.textMuted, 11.2f)
        col.addView(titleTv)
        col.addView(subTv)
        row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
        row.addView(DockGlyphView(this).apply {
            this.glyph = DockGlyph.CHEVRON_RIGHT
            tint = palette.textMuted
        }, LinearLayout.LayoutParams(dp(16), dp(16)))
        return Triple(row, titleTv, subTv)
    }

    private fun refreshDeviceLabels() {
        val inChoice = VlkRouting.currentLabel(audioManager, isInput = true)
        val outChoice = VlkRouting.currentLabel(audioManager, isInput = false)
        studioInputDevTv?.text = inChoice.label
        studioInputDevSubTv?.text = inChoice.detail
        studioOutputDevTv?.text = outChoice.label
        studioOutputDevSubTv?.text = outChoice.detail
    }

    private fun openDevicePickerSheet(isInput: Boolean) {
        val dlg = Dialog(this)
        dlg.requestWindowFeature(Window.FEATURE_NO_TITLE)
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = glass(palette.sheetBg, 28f, palette.borderStrong, isDark = palette.isDark)
            setPadding(dp(18), dp(16), dp(18), dp(22))
        }
        val hdr = makeRow()
        hdr.addView(makeText(if (isInput) "Select Input Device" else "Select Output Device", palette.textPrimary, 17f, bold = true), LinearLayout.LayoutParams(0, -2, 1f))
        hdr.addView(closeCircleButton { dlg.dismiss() })
        box.addView(hdr)
        box.addGap(10)

        val choices = VlkRouting.listDevices(audioManager, isInput)
        val currentId = if (isInput) VlkRouting.inputId else VlkRouting.outputId

        choices.forEachIndexed { idx, ch ->
            val selected = ch.id == currentId
            val item = makeRow().apply {
                background = glass(
                    if (selected) palette.accentSoft else withAlpha(if (palette.isDark) Color.WHITE else 0xFF151828.toInt(), if (palette.isDark) 0x0C else 0x08),
                    16f,
                    if (selected) withAlpha(palette.accent, 0x6E) else 0,
                    isDark = palette.isDark,
                    strokeDp = 0.7f,
                    topSheen = false
                )
                setPadding(dp(12), dp(11), dp(12), dp(11))
                isClickable = true
                setOnClickListener {
                    if (isInput) {
                        VlkRouting.selectInput(ch)
                    } else {
                        val inComm = p2pState() != "idle"
                        VlkRouting.selectOutput(audioManager, ch, inCallOrComm = inComm)
                        when (ch.kind) {
                            "speaker" -> speakerOn = true
                            "earpiece", "bluetooth", "wired", "usb" -> speakerOn = false
                        }
                        updateDockButtons()
                        refreshNotification()
                    }
                    refreshDeviceLabels()
                    showBanner("success", "${if (isInput) "Input" else "Output"}: ${ch.label}")
                    dlg.dismiss()
                }
                pressable(scaleDown = 0.97f, haptic = true)
            }
            val g = when (ch.kind) {
                "bluetooth" -> DockGlyph.BLUETOOTH
                "wired" -> DockGlyph.HEADPHONES
                "usb" -> DockGlyph.USB
                "speaker" -> DockGlyph.SPEAKER
                "earpiece" -> DockGlyph.EARPIECE
                else -> if (isInput) DockGlyph.MIC else DockGlyph.SPEAKER
            }
            item.addView(DockGlyphView(this).apply {
                glyph = g
                tint = if (selected) palette.accent else palette.textSecondary
            }, LinearLayout.LayoutParams(dp(20), dp(20)))
            item.addHGap(12)
            val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
            col.addView(makeText(ch.label, if (selected) palette.textPrimary else palette.textSecondary, 13.5f, bold = true))
            col.addView(makeText(ch.detail, palette.textMuted, 11.2f))
            item.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
            if (selected) {
                item.addView(DockGlyphView(this).apply {
                    glyph = DockGlyph.CHECK
                    tint = palette.accent
                }, LinearLayout.LayoutParams(dp(18), dp(18)))
            }
            box.addView(item, LinearLayout.LayoutParams(-1, -2).apply {
                if (idx > 0) topMargin = dp(8)
            })
        }

        val wrap = FrameLayout(this).apply { setPadding(dp(12), dp(12), dp(12), dp(14)) }
        wrap.addView(box, FrameLayout.LayoutParams(-1, -2))
        dlg.setContentView(wrap)
        dlg.window?.apply {
            setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
            setLayout(-1, -2)
            setGravity(Gravity.BOTTOM)
        }
        dlg.applyGlassBlur(palette.isDark)
        box.translationY = dp(320).toFloat()
        dlg.show()
        box.animate().translationY(0f).setDuration(380L).setInterpolator(SPRING).start()
    }

    private fun runOutputTestPing() {
        studioPingBtn?.text = "Playing…"
        studioPingBtn?.isEnabled = false
        thread(name = "vlk-test-ping", isDaemon = true) {
            val ok = VlkAudioEngine.playTestPingBlocking(48000)
            mainHandler.post {
                studioPingBtn?.text = "Test Ping"
                studioPingBtn?.isEnabled = true
                showBanner(if (ok) "success" else "warning", if (ok) "Output ping played cleanly." else "Could not play output ping.")
            }
        }
    }

    // =========================================================================
    // PAGE 2: CALL (Setup + Live Stage)
    // =========================================================================

    private fun buildCallSetupView() {
        val scroll = ScrollView(this).apply {
            isFillViewport = true
            isVerticalScrollBarEnabled = false
            clipToPadding = false
        }
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(10), dp(16), dp(108))
        }

        callSetupTitleTv = makeText(if (p2pRoleHost) "New Call" else "Join Call", palette.textPrimary, 26f, bold = true)
        box.addView(callSetupTitleTv)
        box.addView(makeText("End-to-end encrypted P2P voice, camera & screen", palette.textMuted, 12.2f))
        box.addGap(12)

        box.addView(
            SlidingPill(this, palette, listOf("Start" to null, "Join" to null), if (p2pRoleHost) 0 else 1) {
                p2pRoleHost = it == 0
                applyCallRoleUi()
            }
        )
        box.addGap(12)

        val card = makeCard(palette, 16, 22)

        // Display name
        card.addView(makeText("YOUR NAME", palette.textMuted, 10.5f, bold = true))
        card.addGap(5)
        val nameIn = makeInput(palette, "Display name", p2pDisplayName)
        nameIn.addTextChangedListener(simpleWatcher { p2pDisplayName = it; savePrefs() })
        card.addView(nameIn)
        card.addDivider(palette, 10)

        // HOST SECTION — ALL AVAILABLE IPs VISIBLE (ZERO "Next IP"!)
        val hostSec = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val ipHdr = makeRow()
        ipHdr.addView(makeText("AVAILABLE ADDRESSES", palette.textMuted, 10.5f, bold = true), LinearLayout.LayoutParams(0, -2, 1f))
        ipHdr.addView(makeButton("Refresh", palette.surfaceBg, palette.accent, 0, 11, 11, 5, 11f, isDark = palette.isDark) {
            refreshHostAddresses()
            showBanner("info", "Network interfaces refreshed.")
        })
        hostSec.addView(ipHdr)
        hostSec.addGap(8)

        callIpListBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        hostSec.addView(callIpListBox)
        hostSec.addGap(10)

        // Invite preview bar with full-visibility link + sleek borderless Copy/Share chips
        val inviteBar = makeRow().apply {
            background = glass(palette.inputBg, 14f, 0, isDark = palette.isDark, topSheen = false)
            setPadding(dp(12), dp(9), dp(8), dp(9))
        }
        val invCol = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        invCol.addView(makeText("INVITE LINK", palette.textMuted, 9.5f, bold = true))
        callInvitePreviewTv = makeText("", palette.accent, 9.6f, bold = true, mono = true).apply {
            maxLines = 1
            isSingleLine = true
            ellipsize = TextUtils.TruncateAt.MIDDLE
        }
        invCol.addView(callInvitePreviewTv)
        inviteBar.addView(invCol, LinearLayout.LayoutParams(0, -2, 1f))
        inviteBar.addHGap(6)
        inviteBar.addView(iconChipButton(DockGlyph.COPY, "Copy", sizeDp = 34) {
            val inv = currentHostInvite()
            copyToClipboard("VoiceLink Invite", inv)
            showBanner("success", "Copied $inv")
        })
        inviteBar.addHGap(5)
        inviteBar.addView(iconChipButton(DockGlyph.SHARE, "Share", sizeDp = 34) {
            val inv = currentHostInvite()
            val send = Intent(Intent.ACTION_SEND).apply {
                type = "text/plain"
                putExtra(Intent.EXTRA_TEXT, inv)
            }
            startActivity(Intent.createChooser(send, "Share VoiceLink Invite"))
        })
        hostSec.addView(inviteBar)
        callHostSection = hostSec
        card.addView(hostSec)

        // JOIN SECTION — Auto-strip voicelink:// + port sync + inline LAN peers
        val joinSec = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        joinSec.addView(makeText("FRIEND'S IP OR INVITE LINK", palette.textMuted, 10.5f, bold = true))
        joinSec.addGap(5)
        val joinRow = makeRow()
        val hostIn = makeInput(palette, "Paste voicelink:// or IP...", p2pTargetHost, mono = true)
        callTargetInput = hostIn
        hostIn.addTextChangedListener(simpleWatcher { raw ->
            if (isRewritingP2pHost) return@simpleWatcher
            if (maybeApplyInviteToP2p(raw, silentIfInvalid = true)) return@simpleWatcher
            p2pTargetHost = raw.trim()
            savePrefs()
        })
        joinRow.addView(hostIn, LinearLayout.LayoutParams(0, -2, 1f))
        joinRow.addHGap(8)
        joinRow.addView(iconChipButton(DockGlyph.PASTE, "Paste") {
            val clip = readClipboard()
            if (!maybeApplyInviteToP2p(clip, silentIfInvalid = false)) {
                val bare = clip.trim()
                if (bare.isNotEmpty() && !bare.contains(" ")) {
                    isRewritingP2pHost = true
                    hostIn.setText(bare)
                    hostIn.setSelection(bare.length)
                    p2pTargetHost = bare
                    isRewritingP2pHost = false
                    savePrefs()
                    showBanner("success", "Pasted IP: $bare")
                } else {
                    showBanner("warning", "Clipboard has no invite link or IP.")
                }
            }
        })
        joinSec.addView(joinRow)
        callJoinPeersBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        joinSec.addView(callJoinPeersBox)
        callJoinSection = joinSec
        card.addView(joinSec)

        card.addDivider(palette, 10)

        // UDP Port
        card.addView(makeText("UDP PORT", palette.textMuted, 10.5f, bold = true))
        card.addGap(5)
        val portIn = makeInput(palette, "48001", p2pPort.toString(), numeric = true, mono = true)
        callPortInput = portIn
        portIn.addTextChangedListener(simpleWatcher { s ->
            if (isRewritingP2pHost) return@simpleWatcher
            s.toIntOrNull()?.takeIf { it in 1..65535 }?.let {
                p2pPort = it
                savePrefs()
                updateInvitePreview()
            }
        })
        card.addView(portIn)
        card.addGap(10)

        // Room secret
        card.addView(makeText("SHARED ROOM SECRET", palette.textMuted, 10.5f, bold = true))
        card.addGap(5)
        val secRow = makeRow()
        val secIn = makeInput(palette, "Enter secret code...", p2pSecret, password = !showP2pSecret, mono = true)
        callSecretInput = secIn
        secIn.addTextChangedListener(simpleWatcher { p2pSecret = it; savePrefs() })
        secRow.addView(secIn, LinearLayout.LayoutParams(0, -2, 1f))
        secRow.addHGap(6)
        val toggleTv = makeButton(if (showP2pSecret) "Hide" else "Show", palette.surfaceBg, palette.textSecondary, 0, 12, 11, 10, 11.5f, isDark = palette.isDark) {
            showP2pSecret = !showP2pSecret
            toggleSecretVisibility(callSecretInput, showP2pSecret, callToggleSecretTv)
        }
        callToggleSecretTv = toggleTv
        secRow.addView(toggleTv)
        secRow.addHGap(6)
        secRow.addView(makeButton("Gen", palette.surfaceBg, palette.accent, 0, 12, 12, 10, 11.5f, isDark = palette.isDark) {
            p2pSecret = generatePassphrase()
            showP2pSecret = true
            callSecretInput?.setText(p2pSecret)
            toggleSecretVisibility(callSecretInput, true, callToggleSecretTv)
            savePrefs()
        })
        card.addView(secRow)
        card.addGap(8)
        card.addDivider(palette, 2)
        card.addView(makeToggleRow(palette, "Remember secret", "Off by default for privacy", p2pRemember) {
            p2pRemember = it
            savePrefs()
        }.first)

        box.addView(card)
        box.addGap(18)

        // MINIMALIST LIQUID-GLASS TRANSPARENT CALL ORB (ZERO GREEN FILL!)
        val orbWrap = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
        }
        val orb = LiquidCallButton(this, palette) { startP2pCallAction() }
        orb.setPulsing(true)
        callOrb = orb
        orbWrap.addView(orb, LinearLayout.LayoutParams(dp(74), dp(74)))
        callOrbCaptionTv = makeText(if (p2pRoleHost) "Start Encrypted Call" else "Join Encrypted Call", palette.textSecondary, 12.2f, bold = true).apply {
            gravity = Gravity.CENTER
            setPadding(0, dp(8), 0, 0)
        }
        orbWrap.addView(callOrbCaptionTv, LinearLayout.LayoutParams(-2, -2).apply {
            gravity = Gravity.CENTER_HORIZONTAL
        })
        box.addView(orbWrap)
        box.addGap(18)

        // Compact Mic Check card
        val micCard = makeCard(palette, 14, 20)
        val mcHdr = makeRow()
        mcHdr.addView(makeText("MIC CHECK", palette.textMuted, 10.5f, bold = true), LinearLayout.LayoutParams(0, -2, 1f))
        callMicLoopBtn = makeButton(if (micLoopback) "Loopback: ON" else "Loopback: OFF", if (micLoopback) palette.accentSoft else palette.surfaceBg, if (micLoopback) palette.accent else palette.textMuted, if (micLoopback) withAlpha(palette.accent, 0x6E) else 0, 10, 10, 5, 10.8f, isDark = palette.isDark) {
            micLoopback = !micLoopback
            refreshMicTestUi()
            if (micTestStop != null) {
                stopMicTest()
                toggleMicTest()
            }
        }
        mcHdr.addView(callMicLoopBtn)
        micCard.addView(mcHdr)
        micCard.addGap(8)
        val mcRow = makeRow()
        callMicBtn = makeButton(if (micTestStop != null) "Stop" else "Test Mic", palette.surfaceBg, palette.textPrimary, 0, 12, 14, 8, 12f, isDark = palette.isDark) {
            toggleMicTest()
        }
        mcRow.addView(callMicBtn)
        mcRow.addHGap(10)
        callMicMeter = MeterBarView(this, palette)
        mcRow.addView(callMicMeter, LinearLayout.LayoutParams(0, dp(8), 1f))
        micCard.addView(mcRow)
        box.addView(micCard)

        scroll.addView(box, ViewGroup.LayoutParams(-1, -2))
        callSetupScroll = scroll
        callPageHost.addView(scroll, FrameLayout.LayoutParams(-1, -1))

        refreshHostAddresses()
        renderDiscoveredPeers(callJoinPeersBox, compact = true)
        applyCallRoleUi()
    }

    private fun applyCallRoleUi() {
        callSetupTitleTv?.text = if (p2pRoleHost) "New Call" else "Join Call"
        callOrbCaptionTv?.text = if (p2pRoleHost) "Start Encrypted Call" else "Join Encrypted Call"
        callHostSection?.visibility = if (p2pRoleHost) View.VISIBLE else View.GONE
        callJoinSection?.visibility = if (p2pRoleHost) View.GONE else View.VISIBLE
        if (p2pRoleHost) updateInvitePreview()
    }

    private fun maybeApplyInviteToP2p(raw: String, silentIfInvalid: Boolean): Boolean {
        val hasHint = raw.contains("voicelink://", ignoreCase = true) ||
            Regex("^\\s*([\\d.]+|\\[[0-9a-fA-F:]+\\]):\\d{2,5}\\s*$").matches(raw)
        if (!hasHint && silentIfInvalid) return false
        val parsed = VlkLocalNet.parseInvite(raw) ?: run {
            if (!silentIfInvalid) showBanner("warning", "No valid invite link found.")
            return false
        }
        isRewritingP2pHost = true
        p2pTargetHost = parsed.host
        callTargetInput?.setText(parsed.host)
        callTargetInput?.setSelection(parsed.host.length)
        parsed.port?.let {
            p2pPort = it
            callPortInput?.setText(it.toString())
        }
        isRewritingP2pHost = false
        savePrefs()
        showBanner("success", "Invite parsed • ${parsed.host} • UDP $p2pPort")
        return true
    }

    private fun hostInterfacesList(): List<LocalInterface> {
        val found = localNet.interfaces
        return if (found.isNotEmpty()) found else listOf(LocalInterface("127.0.0.1", "Loopback", "ipv4"))
    }

    private fun currentHostInvite(): String {
        val list = hostInterfacesList()
        val ip = list.firstOrNull { it.ip == selectedHostIp }?.ip ?: list.first().ip
        return VlkLocalNet.buildInviteLink(ip, p2pPort)
    }

    private fun updateInvitePreview() {
        callInvitePreviewTv?.text = currentHostInvite()
    }

    private fun refreshHostAddresses() {
        localNet = VlkLocalNet.inspect()
        val list = hostInterfacesList()
        if (list.none { it.ip == selectedHostIp }) {
            selectedHostIp = list.first().ip
        }
        val box = callIpListBox
        if (box != null) {
            box.removeAllViews()
            list.forEachIndexed { idx, iface ->
                val selected = iface.ip == selectedHostIp
                val row = makeRow().apply {
                    background = glass(
                        if (selected) palette.accentSoft else withAlpha(if (palette.isDark) Color.WHITE else 0xFF151828.toInt(), if (palette.isDark) 0x0C else 0x08),
                        14f,
                        if (selected) withAlpha(palette.accent, 0x6E) else 0,
                        isDark = palette.isDark,
                        strokeDp = 0.7f,
                        topSheen = false
                    )
                    setPadding(dp(12), dp(10), dp(12), dp(10))
                    isClickable = true
                    setOnClickListener {
                        selectedHostIp = iface.ip
                        savePrefs()
                        refreshHostAddresses()
                    }
                    pressable(scaleDown = 0.97f, haptic = true)
                }
                val glyph = when (iface.kind) {
                    "tailscale" -> DockGlyph.SHIELD
                    "wifi" -> DockGlyph.WIFI
                    "ethernet" -> DockGlyph.PULSE
                    else -> DockGlyph.INFO
                }
                row.addView(DockGlyphView(this).apply {
                    this.glyph = glyph
                    tint = if (selected) palette.accent else palette.textMuted
                    strokeScale = 0.88f
                }, LinearLayout.LayoutParams(dp(18), dp(18)))
                row.addHGap(10)
                val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
                val labelColor = if (selected) palette.accent else palette.textSecondary
                col.addView(makeText(iface.label, labelColor, 11f, bold = true))
                val ipTextSize = if (iface.ip.length > 18) 11.2f else 12.8f
                col.addView(makeText(iface.ip, palette.textPrimary, ipTextSize, bold = true, mono = true).apply {
                    maxLines = 1
                    isSingleLine = true
                    ellipsize = TextUtils.TruncateAt.MIDDLE
                })
                row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
                row.addHGap(8)
                val dot = FrameLayout(this).apply {
                    background = roundedBg(
                        if (selected) palette.accent else 0,
                        10,
                        if (selected) palette.accent else withAlpha(palette.textMuted, 0x55),
                        1
                    )
                    if (selected) {
                        addView(DockGlyphView(context).apply {
                            this.glyph = DockGlyph.CHECK
                            tint = if (palette.isDark) Color.parseColor("#0B0B10") else Color.WHITE
                        }, FrameLayout.LayoutParams(dp(12), dp(12), Gravity.CENTER))
                    }
                }
                row.addView(dot, LinearLayout.LayoutParams(dp(20), dp(20)))
                box.addView(row, LinearLayout.LayoutParams(-1, -2).apply {
                    if (idx > 0) topMargin = dp(6)
                })
            }
            updateInvitePreview()
        }
        renderSettingsInterfaces()
    }

    private fun renderDiscoveredPeers(container: LinearLayout?, compact: Boolean) {
        if (container == null) return
        container.removeAllViews()
        if (discoveredPeers.isEmpty()) {
            if (!compact) {
                container.addView(makeText("Listening for LAN peers (_voicelink._udp.local)…", palette.textMuted, 11.5f))
            }
            return
        }
        if (compact) {
            container.addGap(10)
            container.addView(makeText("NEARBY ON LAN (${discoveredPeers.size})", palette.textMuted, 10.5f, bold = true))
            container.addGap(6)
        }
        discoveredPeers.forEachIndexed { idx, peer ->
            val name = peer["name"] as? String ?: "Peer"
            val addr = peer["address"] as? String ?: return@forEachIndexed
            val port = (peer["port"] as? Number)?.toInt() ?: 48001
            val row = makeRow().apply {
                background = glass(
                    withAlpha(if (palette.isDark) Color.WHITE else 0xFF151828.toInt(), if (palette.isDark) 0x0C else 0x08),
                    14f, 0, isDark = palette.isDark, topSheen = false
                )
                setPadding(dp(12), dp(9), dp(12), dp(9))
                isClickable = true
                setOnClickListener {
                    p2pRoleHost = false
                    p2pTargetHost = addr
                    p2pPort = port
                    isRewritingP2pHost = true
                    callTargetInput?.setText(addr)
                    callPortInput?.setText(port.toString())
                    isRewritingP2pHost = false
                    savePrefs()
                    applyCallRoleUi()
                    settingsDialog?.dismiss()
                    goToPage(PAGE_CALL, animated = true)
                    showBanner("success", "Selected $name ($addr:$port)")
                }
                pressable(scaleDown = 0.97f, haptic = true)
            }
            row.addView(DockGlyphView(this).apply {
                glyph = DockGlyph.WIFI
                tint = palette.emerald
            }, LinearLayout.LayoutParams(dp(18), dp(18)))
            row.addHGap(10)
            val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
            col.addView(makeText(name, palette.textPrimary, 12.8f, bold = true))
            col.addView(makeText("$addr:$port", palette.textMuted, 11.2f, mono = true))
            row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
            row.addView(makeText("Use", palette.accent, 11.5f, bold = true))
            container.addView(row, LinearLayout.LayoutParams(-1, -2).apply {
                if (idx > 0) topMargin = dp(6)
            })
        }
    }

    private fun buildCallActiveView() {
        callActiveContainer?.let { callPageHost.removeView(it) }
        val container = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(12), dp(8), dp(12), dp(14))
        }

        // Sleek compact header
        val head = makeRow()
        activeStatusDot = StatusDotView(this)
        head.addView(activeStatusDot, LinearLayout.LayoutParams(dp(14), dp(14)))
        head.addHGap(6)
        val tCol = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        activeTitleTv = makeText("Connecting…", palette.textPrimary, 16f, bold = true)
        tCol.addView(activeTitleTv)
        activeFpTv = makeText("Negotiating E2EE…", palette.emerald, 10.2f, mono = true).apply {
            maxLines = 1
            isSingleLine = true
            ellipsize = TextUtils.TruncateAt.MIDDLE
        }
        tCol.addView(activeFpTv)
        head.addView(tCol, LinearLayout.LayoutParams(0, -2, 1f))

        activeRttChipTv = makeButton("—", palette.cardBg, palette.emerald, palette.border, 12, 10, 5, 10.8f, isDark = palette.isDark) {
            browsingCallInBackground = true
            goToPage(PAGE_STUDIO, animated = true)
        }
        head.addView(activeRttChipTv)
        head.addHGap(6)
        activeTimerTv = makeText("00:00", palette.textSecondary, 12.5f, bold = true, mono = true)
        head.addView(activeTimerTv)
        head.addHGap(6)
        val moreBtn = FrameLayout(this).apply {
            background = glass(palette.surfaceBg, 18f, palette.border, isDark = palette.isDark)
            contentDescription = "Call options"
            addView(DockGlyphView(context).apply {
                glyph = DockGlyph.MORE
                tint = palette.textPrimary
            }, FrameLayout.LayoutParams(dp(18), dp(18), Gravity.CENTER))
            setOnClickListener { openCallMoreSheet() }
            pressable(scaleDown = 0.90f, haptic = true)
        }
        head.addView(moreBtn, LinearLayout.LayoutParams(dp(36), dp(36)))
        container.addView(head)
        container.addGap(10)

        // Adaptive video/screen/avatar stage
        val s = CallStage(
            this,
            onExpand = { openFullscreen(if (it === stage?.screen) "screen" else "cam") },
            onFlipSelf = { camera.flipCamera() }
        ).apply { minimumHeight = dp(320) }
        stage = s
        s.me.name("You")
        s.me.setBadge(if (selfCameraOn) "Cam On" else "Cam Off")
        s.setSelfCamVisible(selfCameraOn)
        s.peer.name(p2pPeerName())
        s.peer.setBadge(if (peerCameraOn) "Cam On" else "Cam Off")
        s.screen.name("${p2pPeerName()}'s screen")
        if (peerCameraOn) s.peer.frame(lastCamBmp)
        if (selfCameraOn) s.me.frame(lastSelfBmp)
        if (peerScreenSharing) {
            s.sharing(true)
            s.screen.setBadge("${screenW}×${screenH} • ${screenFps.toInt()} FPS")
            s.screen.frame(lastScreenBmp)
        }
        container.addView(s, LinearLayout.LayoutParams(-1, 0, 1f))

        // Optional PTT pad
        val pttPad = makeButton("HOLD TO TALK", palette.surfaceBg, palette.textPrimary, palette.border, 22, 16, 13, 12.5f, isDark = palette.isDark) {}
        pttPad.tag = NO_SWIPE
        pttPad.visibility = if (p2pPttMode) View.VISIBLE else View.GONE
        attachPttHandler(pttPad)
        activePttPad = pttPad
        container.addView(pttPad, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })

        // Single spacious floating Liquid-Glass 5-button Call Dock
        val dock = makeRow().apply {
            background = glass(palette.dockBg, 32f, palette.borderStrong, isDark = palette.isDark)
            setPadding(dp(8), dp(12), dp(8), dp(10))
        }
        btnMute = DockActionView(this, "Mute", circleSizeDp = 50) {
            p2pMuted = !p2pMuted
            p2pEngine.muted = p2pMuted
            studioMuteSw?.setChecked(p2pMuted, animate = true, notify = false)
            updateDockButtons()
            refreshNotification()
        }
        btnCam = DockActionView(this, "Cam", circleSizeDp = 50) { toggleCameraAction() }
        btnSpeaker = DockActionView(this, "Speaker", circleSizeDp = 50) {
            speakerOn = !speakerOn
            VlkRouting.applySpeakerFlag(audioManager, speakerOn)
            updateDockButtons()
            refreshNotification()
        }
        btnShare = DockActionView(this, "Share", circleSizeDp = 50) { toggleScreenShareAction() }
        btnEnd = DockActionView(this, "End", circleSizeDp = 50) { stopP2pCallAction() }.apply {
            applyStyle(
                DockGlyph.END_CALL,
                "End",
                withAlpha(palette.rose, 0xD8),
                withAlpha(Color.WHITE, 0x35),
                Color.WHITE,
                palette.rose,
                isDark = palette.isDark
            )
        }
        listOf(btnMute!!, btnCam!!, btnSpeaker!!, btnShare!!, btnEnd!!).forEach {
            dock.addView(it, LinearLayout.LayoutParams(0, -2, 1f))
        }
        container.addView(dock, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(12) })

        callActiveContainer = container
        callPageHost.addView(container, FrameLayout.LayoutParams(-1, -1))
        updateDockButtons()
    }

    private fun swapCallSubView(activeNow: Boolean) {
        if (activeNow) {
            if (callActiveContainer == null) buildCallActiveView()
            callSetupScroll?.visibility = View.GONE
            callActiveContainer?.let { v ->
                v.alpha = 0f
                v.translationY = dp(20).toFloat()
                v.visibility = View.VISIBLE
                v.animate().alpha(1f).translationY(0f).setDuration(360L).setInterpolator(SPRING).start()
            }
        } else {
            callActiveContainer?.let { v ->
                callPageHost.removeView(v)
                callActiveContainer = null
                stage = null
            }
            callSetupScroll?.visibility = View.VISIBLE
        }
    }

    private fun updateDockButtons() {
        btnMute?.applyStyle(
            glyph = if (p2pMuted) DockGlyph.MIC_OFF else DockGlyph.MIC,
            label = if (p2pMuted) "Muted" else "Mute",
            circleFill = if (p2pMuted) palette.roseSoft else palette.surfaceBg,
            circleStroke = if (p2pMuted) palette.rose else palette.border,
            iconTint = if (p2pMuted) palette.rose else palette.textPrimary,
            captionColor = if (p2pMuted) palette.rose else palette.textMuted,
            isDark = palette.isDark
        )
        btnSpeaker?.applyStyle(
            glyph = if (speakerOn) DockGlyph.SPEAKER else DockGlyph.EARPIECE,
            label = if (speakerOn) "Speaker" else "Phone",
            circleFill = if (speakerOn) palette.accentSoft else palette.surfaceBg,
            circleStroke = if (speakerOn) palette.accent else palette.border,
            iconTint = if (speakerOn) palette.accent else palette.textSecondary,
            captionColor = if (speakerOn) palette.accent else palette.textMuted,
            isDark = palette.isDark
        )
        btnCam?.applyStyle(
            glyph = if (selfCameraOn) DockGlyph.CAM else DockGlyph.CAM_OFF,
            label = "Cam",
            circleFill = if (selfCameraOn) palette.accent else palette.surfaceBg,
            circleStroke = if (selfCameraOn) palette.accent else palette.border,
            iconTint = if (selfCameraOn) Color.WHITE else palette.textPrimary,
            captionColor = if (selfCameraOn) palette.accent else palette.textMuted,
            isDark = palette.isDark
        )
        btnShare?.applyStyle(
            glyph = if (selfScreenSharing) DockGlyph.STOP_SHARE else DockGlyph.SHARE,
            label = if (selfScreenSharing) "Stop" else "Share",
            circleFill = if (selfScreenSharing) palette.accentSoft else palette.surfaceBg,
            circleStroke = if (selfScreenSharing) palette.accent else palette.border,
            iconTint = if (selfScreenSharing) palette.accent else palette.textPrimary,
            captionColor = if (selfScreenSharing) palette.accent else palette.textMuted,
            isDark = palette.isDark
        )
    }

    // =========================================================================
    // BLURRED LIQUID-GLASS SETTINGS SHEET (NO Stats inside!)
    // =========================================================================

    private fun openSettingsSheet() {
        settingsDialog?.dismiss()
        localNet = VlkLocalNet.inspect()

        val dlg = Dialog(this)
        dlg.requestWindowFeature(Window.FEATURE_NO_TITLE)
        val sheet = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = glass(palette.sheetBg, 28f, palette.borderStrong, isDark = palette.isDark)
            setPadding(dp(18), dp(14), dp(18), dp(22))
        }

        // Grab handle + title
        val handle = View(this).apply {
            background = roundedBg(if (palette.isDark) 0x44FFFFFF else 0x330F172A, 3)
        }
        sheet.addView(handle, LinearLayout.LayoutParams(dp(40), dp(4)).apply {
            gravity = Gravity.CENTER_HORIZONTAL
            bottomMargin = dp(12)
        })
        val hdr = makeRow()
        hdr.addView(makeText("Settings", palette.textPrimary, 21f, bold = true), LinearLayout.LayoutParams(0, -2, 1f))
        hdr.addView(closeCircleButton { dlg.dismiss() })
        sheet.addView(hdr)
        sheet.addGap(10)

        val scroll = ScrollView(this).apply { isVerticalScrollBarEnabled = false }
        val body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }

        // 1. APPEARANCE
        body.addView(sectionHeader("APPEARANCE"))
        val appCard = settingsGroup()
        val (themeRow, _) = makeToggleRow(
            palette,
            if (darkMode) "Dark Liquid Glass" else "Light Frost Glass",
            "Switch between OLED obsidian and pearl frost",
            darkMode
        ) { newDark ->
            if (newDark != darkMode) {
                darkMode = newDark
                palette = if (darkMode) VlkThemes.OLED_DARK else VlkThemes.LIGHT
                savePrefs()
                dlg.dismiss()
                buildShell()
                updateChromeVisibility(animate = false)
                updateLiveTelemetryViews(forceText = true)
            }
        }
        appCard.addView(themeRow)
        body.addView(appCard)
        body.addGap(14)

        // 2. NETWORK
        val netHdr = makeRow()
        netHdr.addView(sectionHeader("NETWORK"), LinearLayout.LayoutParams(0, -2, 1f))
        netHdr.addView(makeButton("Refresh", palette.surfaceBg, palette.accent, 0, 10, 10, 4, 11f, isDark = palette.isDark) {
            refreshHostAddresses()
            showBanner("info", "Interfaces refreshed.")
        })
        body.addView(netHdr)
        body.addGap(4)
        val netCard = settingsGroup()
        settingsNetBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        netCard.addView(settingsNetBox)
        renderSettingsInterfaces()
        netCard.addDivider(palette, 8)
        netCard.addView(makeText("DISCOVERED PEERS", palette.textMuted, 10f, bold = true))
        netCard.addGap(6)
        settingsPeersBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        netCard.addView(settingsPeersBox)
        renderDiscoveredPeers(settingsPeersBox, compact = false)
        body.addView(netCard)
        body.addGap(14)

        // 3. SECURITY
        body.addView(sectionHeader("SECURITY"))
        val secCard = settingsGroup()
        val fp = p2pSnap["fingerprint"] as? String ?: streamSnap["fingerprint"] as? String
        if (!fp.isNullOrBlank()) {
            secCard.addView(makeText("Active Session Key", palette.textMuted, 10.5f, bold = true))
            secCard.addView(makeText(fp, palette.emerald, 12.2f, bold = true, mono = true))
            secCard.addDivider(palette, 6)
        }
        secCard.addView(
            makeText(
                "• AEAD: ChaCha20-Poly1305 (RFC 8439)\n" +
                    "• Key Exchange: X25519 PFS (RFC 7748)\n" +
                    "• KDF: Argon2id per-session subkeys\n" +
                    "• Video / Cam: Domain-separated (0x16 / 0x18)\n" +
                    "• Replay Window: Sliding 64-packet nonce guard\n" +
                    "• Cloud Backup: Disabled (allowBackup=false)",
                palette.textSecondary,
                11.6f,
                mono = true
            )
        )
        secCard.addDivider(palette, 6)
        secCard.addView(makeToggleRow(palette, "Remember call secret", "Off by default for privacy", p2pRemember) {
            p2pRemember = it
            savePrefs()
        }.first)
        secCard.addView(makeToggleRow(palette, "Remember stream passphrase", "Stored locally only", streamRemember) {
            streamRemember = it
            savePrefs()
        }.first)
        body.addView(secCard)
        body.addGap(14)

        // 4. ABOUT & DEVICE INFO (No Stats!)
        body.addView(sectionHeader("ABOUT & DEVICE"))
        val aboutCard = settingsGroup()
        aboutCard.addView(
            makeText(
                "App Version : VoiceLink v1.3.0\n" +
                    "Protocol    : VLK1 • 48 kHz PCM16 Lossless\n" +
                    "Device      : ${Build.MANUFACTURER} ${Build.MODEL}\n" +
                    "Android     : ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})",
                palette.textSecondary,
                11.6f,
                mono = true
            )
        )
        aboutCard.addDivider(palette, 8)
        aboutCard.addView(makeButton("Clear Event Log", palette.surfaceBg, palette.rose, withAlpha(palette.rose, 0x66), 12, 12, 9, 12f, isDark = palette.isDark) {
            eventLog.clear()
            studioLogTv?.text = "No events yet."
            showBanner("info", "Event log cleared.")
        })
        body.addView(aboutCard)

        scroll.addView(body)
        val maxH = (resources.displayMetrics.heightPixels * 0.72f).toInt()
        sheet.addView(scroll, LinearLayout.LayoutParams(-1, maxH))

        val wrap = FrameLayout(this).apply { setPadding(dp(10), dp(10), dp(10), dp(10)) }
        wrap.addView(sheet, FrameLayout.LayoutParams(-1, -2))
        dlg.setContentView(wrap)
        dlg.setOnDismissListener {
            settingsPeersBox = null
            settingsNetBox = null
            if (settingsDialog === dlg) settingsDialog = null
        }
        dlg.window?.apply {
            setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
            setLayout(-1, -2)
            setGravity(Gravity.BOTTOM)
        }
        dlg.applyGlassBlur(palette.isDark, blurRadiusPx = 52)
        settingsDialog = dlg
        sheet.translationY = dp(480).toFloat()
        dlg.show()
        sheet.animate().translationY(0f).setDuration(400L).setInterpolator(SPRING).start()
    }

    private fun renderSettingsInterfaces() {
        val box = settingsNetBox ?: return
        box.removeAllViews()
        hostInterfacesList().forEachIndexed { idx, iface ->
            val row = makeRow().apply {
                setPadding(0, dp(5), 0, dp(5))
                isClickable = true
                setOnClickListener {
                    copyToClipboard(iface.label, iface.ip)
                    showBanner("success", "Copied ${iface.ip}")
                }
            }
            val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
            col.addView(makeText(iface.label, palette.textMuted, 10.5f, bold = true))
            col.addView(makeText(iface.ip, palette.textPrimary, 12.2f, bold = true, mono = true))
            row.addView(col, LinearLayout.LayoutParams(0, -2, 1f))
            row.addView(DockGlyphView(this).apply {
                glyph = DockGlyph.COPY
                tint = palette.accent
            }, LinearLayout.LayoutParams(dp(16), dp(16)))
            box.addView(row)
            if (idx < hostInterfacesList().lastIndex) box.addDivider(palette, 2)
        }
    }

    private fun openCallMoreSheet() {
        val dlg = Dialog(this)
        dlg.requestWindowFeature(Window.FEATURE_NO_TITLE)
        val sheet = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = glass(palette.sheetBg, 28f, palette.borderStrong, isDark = palette.isDark)
            setPadding(dp(18), dp(16), dp(18), dp(22))
        }
        val hdr = makeRow()
        hdr.addView(makeText("Call Controls", palette.textPrimary, 18f, bold = true), LinearLayout.LayoutParams(0, -2, 1f))
        hdr.addView(closeCircleButton { dlg.dismiss() })
        sheet.addView(hdr)
        sheet.addGap(8)

        sheet.addView(makeSliderRow(palette, "Friend Volume", 200, (p2pPeerVol * 100).toInt(), { "$it%" }) {
            p2pPeerVol = it / 100f
            p2pEngine.peerVolume = p2pPeerVol
            savePrefs()
        }.first)
        sheet.addDivider(palette, 4)
        sheet.addView(makeToggleRow(palette, "Deafen", "Mute incoming voice", p2pDeafened) {
            p2pDeafened = it; p2pEngine.deafened = it; studioDeafenSw?.setChecked(it, true, false)
        }.first)
        sheet.addView(makeToggleRow(palette, "Push-to-Talk", "Hold button to transmit", p2pPttMode) {
            p2pPttMode = it; p2pEngine.pttMode = it; studioPttSw?.setChecked(it, true, false)
            activePttPad?.visibility = if (it) View.VISIBLE else View.GONE
            studioPttPad?.visibility = if (it) View.VISIBLE else View.GONE
            savePrefs()
        }.first)
        sheet.addView(makeToggleRow(palette, "Noise Gate", null, p2pGate) {
            p2pGate = it; p2pEngine.gateEnabled = it; dspState.gateEnabled = it; savePrefs()
        }.first)
        sheet.addView(makeToggleRow(palette, "High-Pass Filter", null, p2pHpf) {
            p2pHpf = it; p2pEngine.hpfEnabled = it; dspState.hpfEnabled = it; savePrefs()
        }.first)
        sheet.addView(makeToggleRow(palette, "Soft Limiter", null, p2pAgc) {
            p2pAgc = it; p2pEngine.agcLimiterEnabled = it; dspState.limiterEnabled = it; savePrefs()
        }.first)
        sheet.addGap(10)

        val actRow = makeRow()
        actRow.addView(makeButton("Audio Devices", palette.surfaceBg, palette.accent, 0, 14, 12, 10, 12f, isDark = palette.isDark) {
            dlg.dismiss()
            openDevicePickerSheet(isInput = false)
        }, LinearLayout.LayoutParams(0, -2, 1f))
        actRow.addHGap(8)
        actRow.addView(makeButton("Open Studio", palette.surfaceBg, palette.textPrimary, 0, 14, 12, 10, 12f, isDark = palette.isDark) {
            dlg.dismiss()
            browsingCallInBackground = true
            goToPage(PAGE_STUDIO, animated = true)
        }, LinearLayout.LayoutParams(0, -2, 1f))
        sheet.addView(actRow)
        if (selfCameraOn) {
            sheet.addGap(8)
            sheet.addView(makeButton("Flip Camera", palette.surfaceBg, palette.textPrimary, 0, 14, 12, 10, 12f, isDark = palette.isDark) {
                camera.flipCamera()
            })
        }

        val wrap = FrameLayout(this).apply { setPadding(dp(12), dp(12), dp(12), dp(12)) }
        wrap.addView(sheet, FrameLayout.LayoutParams(-1, -2))
        dlg.setContentView(wrap)
        dlg.window?.apply {
            setBackgroundDrawable(ColorDrawable(Color.TRANSPARENT))
            setLayout(-1, -2)
            setGravity(Gravity.BOTTOM)
        }
        dlg.applyGlassBlur(palette.isDark)
        sheet.translationY = dp(360).toFloat()
        dlg.show()
        sheet.animate().translationY(0f).setDuration(360L).setInterpolator(SPRING).start()
    }

    // =========================================================================
    // LIVE TELEMETRY UPDATE (In-place, zero rebuilds, frame-paced!)
    // =========================================================================

    private fun updateLiveTelemetryViews(forceText: Boolean = false) {
        val pState = p2pState()
        val sState = streamState()

        // Stream status text + color + pulse
        val sRtt = (streamSnap["rttMs"] as? Number)?.toInt() ?: 0
        val sKbps = (streamSnap["bitrateKbps"] as? Number)?.toDouble() ?: 0.0
        val (streamLabel, streamColor, streamPulse) = when (sState) {
            "starting" -> Triple("Starting…", palette.amber, true)
            "handshaking" -> Triple("Handshaking (E2EE)…", palette.amber, true)
            "listening" -> Triple("Waiting for peer • UDP:$streamPort", palette.accent, true)
            "live" -> Triple("Streaming Live • ${sRtt} ms", palette.emerald, true)
            else -> Triple("Disconnected", palette.textMuted, false)
        }

        // Top bar live status
        val (topText, topColor, topPulse) = when (pState) {
            "in_call" -> Triple("Call Live • ${p2pRttMs().toInt()} ms", palette.emerald, true)
            "listening" -> Triple("Listening • UDP:$p2pPort", palette.accent, true)
            "connecting" -> Triple("Connecting…", palette.amber, true)
            else -> Triple(streamLabel, streamColor, streamPulse)
        }
        if (::topStatusTv.isInitialized) {
            topStatusTv.text = topText
            topStatusTv.setTextColor(topColor)
            topStatusDot.setState(topColor, topPulse)
        }
        if (::backdropView.isInitialized) {
            backdropView.setLiveState(pState == "in_call" || sState == "live")
        }

        // Stream hero card
        streamHeroDot?.setState(streamColor, streamPulse)
        streamHeroTitleTv?.text = when (sState) {
            "live" -> "Streaming Live"
            "listening" -> "Waiting for Peer"
            "handshaking" -> "Negotiating E2EE…"
            "starting" -> "Starting Engine…"
            else -> "Disconnected"
        }
        streamHeroSubTv?.text = when (sState) {
            "live" -> String.format(Locale.US, "%s • %d ms • %.0f kbps", (streamSnap["peer"] as? String) ?: streamTargetHost, sRtt, sKbps)
            "listening" -> "Listening on UDP:$streamPort"
            "handshaking" -> "Verifying passphrase & X25519 keys…"
            "starting" -> (streamSnap["detail"] as? String) ?: "Opening audio hardware…"
            else -> "Ready to connect on UDP:$streamPort"
        }
        val sFp = streamSnap["fingerprint"] as? String
        if (sState == "live" && !sFp.isNullOrBlank()) {
            streamHeroFpTv?.text = "Key: $sFp"
            streamHeroFpTv?.visibility = View.VISIBLE
        } else {
            streamHeroFpTv?.visibility = View.GONE
        }
        val sActive = sState != "disconnected"
        streamActionBtn?.let { btn ->
            val targetLabel = if (sActive) "Stop Encrypted Stream" else "Start Encrypted Stream"
            if (btn.text.toString() != targetLabel) {
                btn.text = targetLabel
                btn.setTextColor(if (sActive) palette.rose else if (palette.isDark) Color.WHITE else palette.accent)
                btn.background = glass(
                    if (sActive) palette.roseSoft else palette.accentSoft,
                    22f,
                    if (sActive) palette.rose else palette.accent,
                    isDark = palette.isDark
                )
            }
        }

        // Live audio meters & waveform scope
        val inLv = if (pState != "idle") ((p2pSnap["localVu"] as? Number)?.toFloat() ?: 0f) else if (sActive) dspState.inRms * 2.4f else micTestLevel
        val txLv = if (pState != "idle") (if (p2pMuted) 0f else inLv) else if (sActive) dspState.txRms * 2.4f else 0f
        val outLv = if (pState != "idle") ((p2pSnap["peerVu"] as? Number)?.toFloat() ?: 0f) else if (sActive) dspState.outRms * 2.4f else 0f
        streamHeroMeter?.level = maxOf(inLv, outLv)

        if (activePage == PAGE_STUDIO) {
            studioInMeter?.level = inLv
            studioTxMeter?.level = txLv
            studioOutMeter?.level = outLv
            val fallbackVu = maxOf(inLv, outLv)
            studioScopeView?.updateFromScope({ dst -> dspState.copyScopeInto(dst) }, fallbackVu = fallbackVu)
            studioGateBadge?.text = if (dspState.gateOpen) "GATE OPEN" else "GATE SHUT"
            studioGateBadge?.setTextColor(if (dspState.gateOpen) palette.emerald else palette.textMuted)
            studioGrBadge?.text = String.format(Locale.US, "GR %.1f dB", dspState.compGrDb)
            studioClipBadge?.visibility = if (dspState.inClip || dspState.txClip || dspState.outClip) View.VISIBLE else View.GONE
        }

        // Active P2P Call header & tiles
        if (pState != "idle") {
            activeStatusDot?.setState(topColor, topPulse)
            activeTitleTv?.text = when (pState) {
                "in_call" -> "Encrypted Call Live"
                "listening" -> "Waiting for Friend…"
                else -> "Connecting…"
            }
            val secs = (p2pSnap["connectedSeconds"] as? Number)?.toLong() ?: 0L
            val timerStr = if (pState == "in_call") String.format(Locale.US, "%02d:%02d", secs / 60, secs % 60) else "UDP:$p2pPort"
            activeTimerTv?.text = timerStr
            activeRttChipTv?.text = if (pState == "in_call") "${p2pRttMs().toInt()} ms" else "—"
            returnCallTv.text = if (pState == "in_call") "Call live • $timerStr • Tap to return" else "Connecting call • Tap to return"

            stage?.peer?.name(if (pState == "in_call") p2pPeerName() else "Waiting…")
            stage?.screen?.name("${p2pPeerName()}'s screen")
            val fp = p2pSnap["fingerprint"] as? String
            val pfs = p2pSnap["pfsActive"] as? Boolean ?: false
            activeFpTv?.text = if (!fp.isNullOrBlank()) "Key: $fp${if (pfs) " • X25519 PFS" else ""}" else "Negotiating E2EE…"

            val localSpk = (p2pSnap["localSpeaking"] as? Boolean ?: false) && !p2pMuted
            val peerSpk = (p2pSnap["peerSpeaking"] as? Boolean ?: false) && !(p2pSnap["peerMuted"] as? Boolean ?: false)
            stage?.peer?.talk(peerSpk)
            stage?.me?.talk(localSpk)
        }

        refreshNotification()

        // Rolling RTT sparkline sample (~1 Hz)
        val curRtt = (if (pState != "idle") p2pSnap["rttMs"] else streamSnap["rttMs"])?.let { (it as? Number)?.toFloat() } ?: 0f
        val nowMs = System.currentTimeMillis()
        if ((pState == "in_call" || sState == "live") && curRtt > 0f && nowMs - lastRttSampleMs >= 900L) {
            lastRttSampleMs = nowMs
            rttRing.addLast(curRtt)
            while (rttRing.size > 60) rttRing.removeFirst()
            studioLatencyGraph?.pushSample(curRtt)
        }

        // Throttle multiline stats formatting (~120 ms)
        if (!forceText && nowMs - lastStatsTextMs < 140L) return
        lastStatsTextMs = nowMs

        studioLatencyGraph?.let { g ->
            studioLatencySummaryTv?.text = String.format(Locale.US, "Avg %.1f ms • Max %.1f ms • Buffer 20 ms", g.avgMs(), g.maxMs())
        }
        studioStatsTv?.let { tv ->
            val src = if (pState != "idle") p2pSnap else streamSnap
            val sent = (src["packetsSent"] as? Number)?.toLong() ?: 0L
            val recv = (src["packetsReceived"] as? Number)?.toLong() ?: 0L
            val lost = (src["packetsLost"] as? Number)?.toLong() ?: 0L
            val replay = (src["replayRejected"] as? Number)?.toLong() ?: 0L
            val authFail = (src["authFailures"] as? Number)?.toLong() ?: 0L
            val underruns = (src["underruns"] as? Number)?.toLong() ?: 0L
            val rtt = (src["rttMs"] as? Number)?.toDouble() ?: 0.0
            val kbps = (src["bitrateKbps"] as? Number)?.toDouble() ?: 0.0
            tv.text = String.format(
                Locale.US,
                "Source           : %s\n" +
                    "Packets Sent     : %,d\n" +
                    "Packets Received : %,d\n" +
                    "Packets Lost     : %,d\n" +
                    "Replay Rejected  : %,d\n" +
                    "Auth Failures    : %,d\n" +
                    "Underruns        : %,d\n" +
                    "Round-Trip (RTT) : %.1f ms\n" +
                    "Audio Bitrate    : %.1f kbps\n" +
                    "Screen RX        : %dx%d @ %.0f FPS (%.0f kbps)\n" +
                    "Camera RX        : %dx%d @ %.0f FPS (%.0f kbps)",
                if (pState != "idle") "P2P Call ($pState)" else "Stream ($sState)",
                sent, recv, lost, replay, authFail, underruns, rtt, kbps,
                screenW, screenH, screenFps, screenKbps,
                camW, camH, camFps, camKbps
            )
        }
    }

    // =========================================================================
    // ACTIONS, FULLSCREEN, PERMISSIONS, MIC TEST, NOTIFICATION CONTROLS
    // =========================================================================

    private fun startP2pCallAction() {
        ensureMicAndRun {
            if (p2pSecret.trim().length < 4) {
                showBanner("error", "Enter a shared Room Secret Code (at least 4 characters).")
                return@ensureMicAndRun
            }
            if (!p2pRoleHost && p2pTargetHost.trim().isEmpty()) {
                showBanner("error", "Enter your friend's IP or paste an invite link.")
                return@ensureMicAndRun
            }
            stopMicTest()
            if (previousAudioMode == null) previousAudioMode = audioManager.mode
            VlkRouting.applySpeakerFlag(audioManager, speakerOn)
            VlkService.start(this, if (p2pRoleHost) "Waiting for friend…" else "Connecting encrypted call…", withProjection = false)
            p2pEngine.muted = p2pMuted
            p2pEngine.deafened = p2pDeafened
            p2pEngine.pttMode = p2pPttMode
            p2pEngine.vadAuto = p2pVadAuto
            p2pEngine.vadThresholdDb = p2pVadThreshDb
            p2pEngine.hpfEnabled = p2pHpf
            p2pEngine.gateEnabled = p2pGate
            p2pEngine.agcLimiterEnabled = p2pAgc
            p2pEngine.callSoundsEnabled = p2pCallSounds
            p2pEngine.peerVolume = p2pPeerVol
            p2pEngine.start(
                role = if (p2pRoleHost) "host" else "join",
                displayName = p2pDisplayName.ifBlank { "Android" },
                targetHost = p2pTargetHost.trim(),
                port = p2pPort,
                passphrase = p2pSecret,
                ipPref = "auto"
            )
            browsingCallInBackground = false
            lastCallActiveRendered = true
            swapCallSubView(true)
            updateChromeVisibility(animate = true)
            updateLiveTelemetryViews(forceText = true)
        }
    }

    private fun stopP2pCallAction() {
        closeFullscreen()
        screenShare.stopCapture(sendStop = true)
        camera.stopCamera(sendStop = true)
        p2pEngine.stop()
        if (!streamEngine.isRunning()) VlkService.stop(this)
        VlkRouting.clearCommunicationRoute(audioManager)
        previousAudioMode?.let { try { audioManager.mode = it } catch (_: Exception) {} }
        previousAudioMode = null
        lastScreenBmp = null
        lastCamBmp = null
        lastSelfBmp = null
        peerScreenSharing = false
        selfScreenSharing = false
        peerCameraOn = false
        selfCameraOn = false
        browsingCallInBackground = false
        liveSessionStartMs = 0L
        rttRing.clear()
        studioLatencyGraph?.clear()
        lastRttSampleMs = 0L
        lastCallActiveRendered = false
        swapCallSubView(false)
        updateChromeVisibility(animate = true)
        updateLiveTelemetryViews(forceText = true)
    }

    private fun toggleScreenShareAction() {
        if (selfScreenSharing) {
            screenShare.stopCapture(sendStop = true)
            selfScreenSharing = false
            updateDockButtons()
            return
        }
        if (!p2pEngine.isRunning()) {
            showBanner("warning", "Start or join a call first.")
            return
        }
        val mpm = getSystemService(Context.MEDIA_PROJECTION_SERVICE) as MediaProjectionManager
        @Suppress("DEPRECATION")
        startActivityForResult(mpm.createScreenCaptureIntent(), REQ_MEDIA_PROJECTION)
    }

    private fun toggleCameraAction() {
        if (selfCameraOn) {
            camera.stopCamera(sendStop = true)
            selfCameraOn = false
            updateDockButtons()
            return
        }
        if (!p2pEngine.isRunning()) {
            showBanner("warning", "Start or join a call first.")
            return
        }
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) != PackageManager.PERMISSION_GRANTED) {
            pendingPermAction = { camera.startCamera(facingFront) }
            ActivityCompat.requestPermissions(this, arrayOf(Manifest.permission.CAMERA), REQ_PERMS_CAM)
            return
        }
        camera.startCamera(facingFront)
    }

    private fun openFullscreen(mode: String) {
        closeFullscreen()
        fsMode = mode
        val dlg = Dialog(this, android.R.style.Theme_Black_NoTitleBar_Fullscreen)
        dlg.requestWindowFeature(Window.FEATURE_NO_TITLE)
        dlg.window?.apply {
            setBackgroundDrawable(ColorDrawable(Color.BLACK))
            addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        }
        val frame = FrameLayout(this).apply { setBackgroundColor(Color.BLACK) }
        val video = VideoStageView(this).apply {
            (if (mode == "screen") lastScreenBmp else lastCamBmp)?.let { setBitmapFrame(it) }
        }
        fsVideoView = video
        frame.addView(video, FrameLayout.LayoutParams(-1, -1))

        val bar = makeRow().apply {
            background = glass(0x9A101420.toInt(), 28f, 0x48FFFFFF, isDark = true)
            setPadding(dp(8), dp(8), dp(8), dp(8))
        }
        val hide = Runnable { bar.animate().alpha(0f).setDuration(250L).withEndAction { bar.visibility = View.GONE }.start() }
        fun showBar() {
            mainHandler.removeCallbacks(hide)
            bar.visibility = View.VISIBLE
            bar.animate().alpha(1f).withEndAction(null).setDuration(150L).start()
            mainHandler.postDelayed(hide, 3500L)
        }
        fun add(label: String, color: Int = 0x26FFFFFF, act: (TextView) -> Unit) {
            lateinit var b: TextView
            b = makeButton(label, color, Color.WHITE, 0x33FFFFFF, 16, 12, 9, 12f, isDark = true) { act(b); showBar() }
            bar.addView(b, LinearLayout.LayoutParams(-2, -2).apply { marginStart = dp(3); marginEnd = dp(3) })
        }
        add("Fill") { video.fill = !video.fill; it.text = if (video.fill) "Fit" else "Fill" }
        add("Rotate") {
            val land = resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE
            requestedOrientation = if (land) ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT else ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        }
        add(if (p2pMuted) "Unmute" else "Mute") {
            p2pMuted = !p2pMuted; p2pEngine.muted = p2pMuted; updateDockButtons(); refreshNotification()
            it.text = if (p2pMuted) "Unmute" else "Mute"
        }
        add("Close", withAlpha(palette.rose, 0xD8)) { closeFullscreen() }
        frame.addView(bar, FrameLayout.LayoutParams(-2, -2, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL).apply { bottomMargin = dp(24) })
        video.onTap = { if (bar.visibility == View.VISIBLE) { mainHandler.removeCallbacks(hide); hide.run() } else showBar() }

        dlg.setContentView(frame)
        dlg.setOnDismissListener {
            mainHandler.removeCallbacks(hide)
            if (fsDialog === dlg || fsDialog == null) {
                fsMode = null; fsVideoView = null; fsDialog = null
                requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            }
        }
        fsDialog = dlg
        dlg.show()
        dlg.window?.let {
            WindowInsetsControllerCompat(it, frame).apply {
                systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                hide(WindowInsetsCompat.Type.systemBars())
            }
        }
        if (mode == "screen" && screenW > screenH) requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        showBar()
    }

    private fun closeFullscreen() {
        fsDialog?.dismiss()
        fsDialog = null
        fsVideoView = null
        fsMode = null
    }

    private fun toggleMicTest() {
        if (micTestStop != null) {
            stopMicTest()
            return
        }
        ensureMicAndRun {
            val stopFlag = AtomicBoolean(false)
            val loop = micLoopback
            val t = thread(name = "vlk-mic-test", isDaemon = true) {
                val rec = VlkAudioEngine.createRecorder(48000, 1, 480, voiceComm = false) ?: run {
                    mainHandler.post {
                        showBanner("error", "Could not open microphone.")
                        micTestStop = null
                        refreshMicTestUi()
                    }
                    return@thread
                }
                val play = if (loop) VlkAudioEngine.createPlayer(48000, 1, 480, voiceComm = false) else null
                val shorts = ShortArray(480)
                try {
                    rec.startRecording()
                    play?.play()
                    while (!stopFlag.get()) {
                        val n = rec.read(shorts, 0, shorts.size)
                        if (n > 0) {
                            var sum = 0.0
                            for (i in 0 until n) {
                                val f = shorts[i] / 32768.0
                                sum += f * f
                            }
                            val rms = sqrt(sum / n).toFloat()
                            micTestLevel = ((VlkDsp.linearToDb(rms) + 60f) / 60f).coerceIn(0f, 1f)
                            if (loop) play?.write(shorts, 0, n)
                        }
                    }
                } finally {
                    micTestLevel = 0f
                    try { rec.stop() } catch (_: Exception) {}
                    try { rec.release() } catch (_: Exception) {}
                    try { play?.stop() } catch (_: Exception) {}
                    try { play?.release() } catch (_: Exception) {}
                }
            }
            micTestStop = { stopFlag.set(true); t.interrupt() }
            refreshMicTestUi()
            mainHandler.removeCallbacks(micMeterUpdater)
            mainHandler.post(micMeterUpdater)
        }
    }

    private fun stopMicTest() {
        mainHandler.removeCallbacks(micMeterUpdater)
        micTestStop?.invoke()
        micTestStop = null
        micTestLevel = 0f
        callMicMeter?.level = 0f
        studioMicMeter?.level = 0f
        refreshMicTestUi()
    }

    private fun refreshMicTestUi() {
        val running = micTestStop != null
        callMicBtn?.text = if (running) "Stop" else "Test Mic"
        callMicBtn?.setTextColor(if (running) palette.rose else palette.textPrimary)
        callMicBtn?.background = glass(if (running) palette.roseSoft else palette.surfaceBg, 12f, if (running) withAlpha(palette.rose, 0x70) else 0, isDark = palette.isDark, topSheen = false)
        studioMicCheckBtn?.text = if (running) "Stop Mic Check" else "Mic Check"
        studioMicCheckBtn?.setTextColor(if (running) palette.rose else palette.textPrimary)
        callMicLoopBtn?.text = if (micLoopback) "Loopback: ON" else "Loopback: OFF"
        callMicLoopBtn?.setTextColor(if (micLoopback) palette.accent else palette.textMuted)
        callMicLoopBtn?.background = glass(if (micLoopback) palette.accentSoft else palette.surfaceBg, 10f, if (micLoopback) withAlpha(palette.accent, 0x6E) else 0, isDark = palette.isDark, topSheen = false)
    }

    private val callControls = object : VlkService.Controls {
        override fun onToggleMute() {
            mainHandler.post {
                if (p2pState() != "idle") {
                    p2pMuted = !p2pMuted
                    p2pEngine.muted = p2pMuted
                    studioMuteSw?.setChecked(p2pMuted, animate = true, notify = false)
                    updateDockButtons()
                } else {
                    val m = !dspState.muted.get()
                    dspState.muted.set(m)
                    studioMuteSw?.setChecked(m, animate = true, notify = false)
                }
                refreshNotification()
            }
        }

        override fun onToggleSpeaker() {
            mainHandler.post {
                speakerOn = !speakerOn
                VlkRouting.applySpeakerFlag(audioManager, speakerOn)
                updateDockButtons()
                refreshNotification()
            }
        }

        override fun onDisconnect() {
            mainHandler.post {
                if (streamEngine.isRunning()) streamEngine.stop()
                if (p2pState() != "idle") stopP2pCallAction()
                else {
                    VlkService.stop(this@MainActivity)
                    updateLiveTelemetryViews(forceText = true)
                }
            }
        }
    }

    private fun refreshNotification() {
        val pState = p2pState()
        val sState = streamState()
        if (pState == "idle" && sState == "disconnected") return
        val inCall = pState != "idle"
        val muted = if (inCall) p2pMuted else dspState.muted.get()
        val title = when {
            inCall && pState == "in_call" -> p2pPeerName()
            inCall -> "VoiceLink Call"
            else -> "VoiceLink Stream"
        }
        val text = when {
            selfScreenSharing -> "Encrypted call • Sharing screen"
            pState == "in_call" -> "Encrypted call • ${if (muted) "Muted" else "${p2pRttMs().toInt()} ms"}"
            inCall -> if (pState == "listening") "Waiting for friend on UDP:$p2pPort" else "Connecting…"
            sState == "live" -> "Streaming audio • ${if (muted) "Muted" else "${(streamSnap["rttMs"] as? Number)?.toInt() ?: 0} ms"}"
            sState == "listening" -> "Waiting for PC on UDP:$streamPort"
            else -> "Connecting encrypted stream…"
        }
        VlkService.update(title, text, muted, speakerOn, liveSessionStartMs)
    }

    private fun ensureMicAndRun(action: () -> Unit) {
        val perms = mutableListOf<String>()
        if (ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            perms.add(Manifest.permission.RECORD_AUDIO)
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        ) {
            perms.add(Manifest.permission.POST_NOTIFICATIONS)
        }
        if (perms.isNotEmpty()) {
            pendingPermAction = action
            ActivityCompat.requestPermissions(this, perms.toTypedArray(), REQ_PERMS_AUDIO)
        } else {
            action()
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == REQ_MEDIA_PROJECTION) {
            if (resultCode == Activity.RESULT_OK && data != null) {
                thread(name = "vlk-mp-start", isDaemon = true) {
                    val ok = screenShare.startCapture(resultCode, data, maxHeight = 720, targetFps = 20)
                    mainHandler.post {
                        if (!ok) showBanner("warning", "Screen share could not start.")
                        updateDockButtons()
                    }
                }
            } else {
                showBanner("warning", "Screen share permission was cancelled.")
            }
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        val act = pendingPermAction
        pendingPermAction = null
        if (requestCode == REQ_PERMS_AUDIO) {
            if (ContextCompat.checkSelfPermission(this, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
                act?.invoke()
            } else {
                showBanner("error", "Microphone permission is required for encrypted calls.")
            }
        } else if (requestCode == REQ_PERMS_CAM) {
            if (ContextCompat.checkSelfPermission(this, Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
                act?.invoke()
            } else {
                showBanner("error", "Camera permission is required to share video.")
            }
        }
    }

    // =========================================================================
    // SMALL UI HELPERS
    // =========================================================================

    private fun attachPttHandler(pad: TextView) {
        pad.setOnTouchListener { v, e ->
            val down = e.actionMasked == MotionEvent.ACTION_DOWN || e.actionMasked == MotionEvent.ACTION_MOVE
            p2pEngine.pttPressed = down
            dspState.pttPressed.set(down)
            val tv = v as TextView
            tv.text = if (down) "TRANSMITTING…" else "HOLD TO TALK"
            tv.setTextColor(if (down) palette.emerald else palette.textPrimary)
            tv.background = glass(
                if (down) palette.emeraldSoft else palette.surfaceBg,
                20f,
                if (down) palette.emerald else palette.border,
                isDark = palette.isDark
            )
            true
        }
    }

    private fun iconChipButton(glyph: DockGlyph, desc: String, sizeDp: Int = 40, onClick: () -> Unit): FrameLayout =
        FrameLayout(this).apply {
            background = glass(palette.surfaceBg, (sizeDp * 0.32f), 0, isDark = palette.isDark, topSheen = false)
            contentDescription = desc
            addView(DockGlyphView(context).apply {
                this.glyph = glyph
                tint = palette.accent
                strokeScale = 0.88f
            }, FrameLayout.LayoutParams(dp((sizeDp * 0.44f).toInt().coerceAtLeast(15)), dp((sizeDp * 0.44f).toInt().coerceAtLeast(15)), Gravity.CENTER))
            setOnClickListener { onClick() }
            pressable(scaleDown = 0.90f, haptic = true)
            layoutParams = LinearLayout.LayoutParams(dp(sizeDp), dp(sizeDp))
        }

    private fun closeCircleButton(onClick: () -> Unit): FrameLayout =
        FrameLayout(this).apply {
            background = glass(palette.surfaceBg, 17f, 0, isDark = palette.isDark, topSheen = false)
            contentDescription = "Close"
            addView(DockGlyphView(context).apply {
                glyph = DockGlyph.CLOSE
                tint = palette.textSecondary
            }, FrameLayout.LayoutParams(dp(14), dp(14), Gravity.CENTER))
            setOnClickListener { onClick() }
            pressable(scaleDown = 0.88f, haptic = true)
            layoutParams = LinearLayout.LayoutParams(dp(34), dp(34))
        }

    private fun statusBadge(label: String, fill: Int, textColor: Int): TextView =
        makeText(label, textColor, 9.8f, bold = true, mono = true).apply {
            background = glass(fill, 10f, 0, isDark = palette.isDark, topSheen = false)
            setPadding(dp(8), dp(4), dp(8), dp(4))
        }

    private fun sectionHeader(label: String): TextView =
        makeText(label, palette.textMuted, 10.5f, bold = true).apply {
            setPadding(dp(4), 0, 0, dp(5))
        }

    private fun settingsGroup(): LinearLayout =
        LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = glass(palette.cardBg, 18f, palette.border, isDark = palette.isDark, strokeDp = 0.65f, topSheen = false)
            setPadding(dp(14), dp(12), dp(14), dp(12))
        }

    private fun toggleSecretVisibility(input: EditText?, visible: Boolean, labelBtn: TextView?) {
        input ?: return
        val sel = input.selectionStart.coerceAtLeast(0)
        input.inputType = if (visible) {
            android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
        } else {
            android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_VARIATION_PASSWORD
        }
        input.typeface = android.graphics.Typeface.MONOSPACE
        input.setSelection(sel.coerceAtMost(input.text.length))
        labelBtn?.text = if (visible) "Hide" else "Show"
    }

    private fun fmtDb(v: Int): String = if (v > 0) "+$v dB" else "$v dB"

    private fun generatePassphrase(): String {
        val alphabet = "23456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
        val rng = java.security.SecureRandom()
        return buildString {
            for (g in 0 until 4) {
                if (g > 0) append('-')
                for (i in 0 until 5) append(alphabet[rng.nextInt(alphabet.length)])
            }
        }
    }

    private fun copyToClipboard(label: String, text: String) {
        val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        cm.setPrimaryClip(ClipData.newPlainText(label, text))
    }

    private fun readClipboard(): String {
        val cm = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        return cm.primaryClip?.getItemAt(0)?.coerceToText(this)?.toString() ?: ""
    }

    private fun simpleWatcher(onText: (String) -> Unit): TextWatcher = object : TextWatcher {
        override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
        override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
        override fun afterTextChanged(s: Editable?) { onText(s?.toString() ?: "") }
    }

    override fun onDestroy() {
        mainHandler.removeCallbacksAndMessages(null)
        VlkRouting.unregisterCallback(audioManager)
        if (VlkService.controls === callControls) VlkService.controls = null
        stopMicTest()
        settingsDialog?.dismiss()
        closeFullscreen()
        screenShare.stopCapture(sendStop = true)
        camera.stopCamera(sendStop = true)
        p2pEngine.stop()
        streamEngine.stop()
        discovery.stop()
        VlkService.stop(this)
        super.onDestroy()
    }
}
