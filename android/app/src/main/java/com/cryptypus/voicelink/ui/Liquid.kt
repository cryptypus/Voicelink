package com.cryptypus.voicelink.ui

import android.animation.TimeInterpolator
import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.transition.ChangeBounds
import android.transition.TransitionManager
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.graphics.ColorUtils
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.roundToInt
import kotlin.math.sin

/** Damped spring: crisp departure, one soft liquid overshoot, smooth settle. */
val SPRING = TimeInterpolator { t -> (1.0 - exp(-7.2 * t) * cos(7.8 * t)).toFloat() }

/** Liquid-glass segmented control / floating bottom nav pill synced 1:1 with SwipePager. */
class SlidingPill(
    c: Context,
    private val p: VlkPalette,
    items: List<Pair<String, DockGlyph?>>,
    initial: Int,
    private val linked: Boolean = false,
    private val floatingDock: Boolean = false,
    private val onSelect: (Int) -> Unit
) : FrameLayout(c) {
    private val hasIcons = items.firstOrNull()?.second != null
    private val cellH = c.dp(if (floatingDock) 52 else if (hasIcons) 48 else 38)
    private val pad = c.dp(4)
    private val lens = View(c).apply {
        val fill = if (p.isDark) withAlpha(Color.WHITE, 0x1E) else withAlpha(Color.WHITE, 0xEC)
        val edge = if (p.isDark) withAlpha(Color.WHITE, 0x2E) else withAlpha(0xFF151828.toInt(), 0x18)
        background = c.glass(fill, if (floatingDock) 26f else 18f, edge, isDark = p.isDark, strokeDp = 0.7f)
    }
    private val row = c.makeRow()
    private val glyphs = mutableListOf<DockGlyphView?>()
    private val labels = mutableListOf<TextView>()
    private var position = initial.toFloat()
    private var anim: ValueAnimator? = null
    private var lastRounded = initial
    var index = initial
        private set

    init {
        val bg = if (floatingDock) p.dockBg else p.surfaceBg
        val outerEdge = if (floatingDock) p.borderStrong else p.border
        background = c.glass(bg, if (floatingDock) 30f else 22f, outerEdge, isDark = p.isDark, strokeDp = 0.7f, topSheen = floatingDock)
        if (floatingDock) {
            elevation = c.dpF(10f)
        }
        setPadding(pad, pad, pad, pad)
        addView(lens, LayoutParams(0, cellH))
        items.forEachIndexed { i, (label, glyph) ->
            val cell = LinearLayout(c).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                isClickable = true
                isFocusable = true
            }
            val gv = glyph?.let { g ->
                DockGlyphView(c).apply { this.glyph = g }.also {
                    cell.addView(it, LinearLayout.LayoutParams(c.dp(20), c.dp(20)))
                }
            }
            glyphs.add(gv)
            val tv = c.makeText(label, p.textMuted, if (hasIcons) 10.5f else 12.5f, bold = true).apply {
                gravity = Gravity.CENTER
                maxLines = 1
                isSingleLine = true
            }
            if (hasIcons) {
                tv.setPadding(0, c.dp(2), 0, 0)
            }
            labels.add(tv)
            cell.addView(tv)
            cell.setOnClickListener {
                performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
                if (linked) {
                    onSelect(i)
                } else if (i != index) {
                    select(i)
                    onSelect(i)
                }
            }
            cell.pressable(scaleDown = 0.94f)
            row.addView(cell, LinearLayout.LayoutParams(0, cellH, 1f))
        }
        addView(row, LayoutParams(-1, cellH))
        tint()
    }

    fun select(i: Int) {
        index = i.coerceIn(0, labels.lastIndex)
        lastRounded = index
        anim?.cancel()
        anim = ValueAnimator.ofFloat(position, index.toFloat()).apply {
            duration = 400
            interpolator = SPRING
            addUpdateListener { setPosition(it.animatedValue as Float, emitHaptic = false) }
            start()
        }
    }

    fun setPosition(pos: Float, emitHaptic: Boolean = true) {
        position = pos
        val rounded = pos.roundToInt().coerceIn(0, labels.lastIndex)
        if (emitHaptic && rounded != lastRounded && linked) {
            lastRounded = rounded
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
        }
        index = rounded
        place()
        tint()
    }

    private fun place() {
        val seg = lens.width
        if (seg <= 0) return
        lens.translationX = position * seg
        val between = abs(position - position.roundToInt()) * 2f // 0 at rest, 1 at midpoint
        lens.scaleX = 1f + between * 0.14f
        lens.scaleY = 1f - between * 0.08f
    }

    private fun tint() {
        val activeColor = if (p.isDark) Color.WHITE else p.accent
        labels.forEachIndexed { i, tv ->
            val f = (1f - abs(position - i)).coerceIn(0f, 1f)
            val c = ColorUtils.blendARGB(p.textMuted, activeColor, f)
            if (tv.currentTextColor != c) {
                tv.setTextColor(c)
                glyphs[i]?.tint = c
            }
        }
    }

    override fun onMeasure(ws: Int, hs: Int) {
        val inner = MeasureSpec.getSize(ws) - paddingLeft - paddingRight
        lens.layoutParams.width = (inner / labels.size.coerceAtLeast(1)).coerceAtLeast(1)
        super.onMeasure(ws, hs)
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        super.onLayout(changed, l, t, r, b)
        place()
    }

    override fun onDetachedFromWindow() {
        anim?.cancel()
        super.onDetachedFromWindow()
    }
}

/** Animated pulsing status dot + single-line status readout. */
class StatusDotView(context: Context) : View(context) {
    private val corePaint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG)
    private val glowPaint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG)
    private var color: Int = 0xFF7D8AA4.toInt()
    private var pulsing = false
    private var phase = 0f

    private val tick = object : Runnable {
        override fun run() {
            if (!pulsing || !isAttachedToWindow) return
            phase = (phase + 0.085f) % (Math.PI * 2.0).toFloat()
            invalidate()
            postOnAnimation(this)
        }
    }

    fun setState(colorInt: Int, shouldPulse: Boolean) {
        if (color == colorInt && pulsing == shouldPulse) return
        color = colorInt
        pulsing = shouldPulse
        removeCallbacks(tick)
        if (pulsing && isAttachedToWindow) postOnAnimation(tick)
        invalidate()
    }

    override fun onDraw(canvas: android.graphics.Canvas) {
        val cx = width * 0.5f
        val cy = height * 0.5f
        val baseR = minOf(width, height) * 0.28f
        if (pulsing) {
            val s = 0.5f + 0.5f * sin(phase.toDouble()).toFloat()
            glowPaint.color = withAlpha(color, (0x20 + s * 0x55).toInt())
            canvas.drawCircle(cx, cy, baseR * (1.2f + s * 0.85f), glowPaint)
        }
        corePaint.color = color
        canvas.drawCircle(cx, cy, baseR, corePaint)
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        if (pulsing) postOnAnimation(tick)
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(tick)
        super.onDetachedFromWindow()
    }
}

/** One participant or shared screen tile with zero-allocation speaking ring & inline camera flip. */
class CallTile(c: Context, private val accent: Int, screen: Boolean) : FrameLayout(c) {
    val video = VideoStageView(c).apply { fill = !screen; visibility = View.GONE }
    private val avatar = c.makeText("", Color.WHITE, 28f, bold = true).apply {
        gravity = Gravity.CENTER
        background = c.glass(withAlpha(accent, 0xCC), 38f, withAlpha(Color.WHITE, 0x55), isDark = true)
    }
    private val label = c.makeText("", Color.WHITE, 12f, bold = true).apply {
        background = c.glass(0x990A0D16.toInt(), 12f, 0x2AFFFFFF, isDark = true, topSheen = false)
        setPadding(c.dp(10), c.dp(4), c.dp(10), c.dp(4))
        maxLines = 1
        isSingleLine = true
    }
    private val badge = c.makeText("", 0xFFE2E8F0.toInt(), 10.5f, bold = true, mono = true).apply {
        background = c.glass(0x990A0D16.toInt(), 10f, 0x28FFFFFF, isDark = true, topSheen = false)
        setPadding(c.dp(8), c.dp(3), c.dp(8), c.dp(3))
        visibility = View.GONE
    }
    val expand = c.makeText("⤢", Color.WHITE, 16f).apply {
        gravity = Gravity.CENTER
        background = c.glass(0x990A0D16.toInt(), 19f, 0x35FFFFFF, isDark = true, topSheen = false)
        visibility = View.GONE
    }
    val flip = DockGlyphView(c).apply {
        glyph = DockGlyph.FLIP
        tint = Color.WHITE
        background = c.glass(0x990A0D16.toInt(), 19f, 0x35FFFFFF, isDark = true, topSheen = false)
        setPadding(c.dp(9), c.dp(9), c.dp(9), c.dp(9))
        visibility = View.GONE
    }

    private val speakingRing = c.roundedBg(0, 22, Color.parseColor("#5CD49A"), 2)
    private val focusedRing = c.roundedBg(0, 22, Color.parseColor("#9BA5FF"), 2)
    private var speaking = false
    private var focused = false

    init {
        val tint = ColorUtils.blendARGB(accent, Color.parseColor("#0C101B"), 0.80f)
        background = c.glass(withAlpha(tint, 0xD8), 22f, 0x2AFFFFFF, isDark = true)
        clipToOutline = true
        addView(video, LayoutParams(-1, -1))
        addView(avatar, LayoutParams(c.dp(76), c.dp(76), Gravity.CENTER))
        addView(label, LayoutParams(-2, -2, Gravity.BOTTOM or Gravity.START).apply {
            setMargins(c.dp(10), 0, 0, c.dp(10))
        })
        addView(badge, LayoutParams(-2, -2, Gravity.TOP or Gravity.START).apply {
            setMargins(c.dp(10), c.dp(10), 0, 0)
        })
        addView(expand, LayoutParams(c.dp(38), c.dp(38), Gravity.TOP or Gravity.END).apply {
            setMargins(0, c.dp(10), c.dp(10), 0)
        })
        addView(flip, LayoutParams(c.dp(38), c.dp(38), Gravity.TOP or Gravity.END).apply {
            setMargins(0, c.dp(10), c.dp(10), 0)
        })
    }

    fun name(n: String) {
        if (label.text.toString() == n) return
        label.text = n
        avatar.text = n.take(1).uppercase()
    }

    fun setBadge(text: String?) {
        if (text.isNullOrBlank()) {
            badge.visibility = View.GONE
        } else {
            if (badge.text.toString() != text) badge.text = text
            badge.visibility = View.VISIBLE
        }
    }

    fun frame(b: Bitmap?) {
        if (b == null) {
            video.clearFrame()
            video.visibility = View.GONE
            avatar.visibility = View.VISIBLE
            return
        }
        if (video.visibility != View.VISIBLE) {
            video.visibility = View.VISIBLE
            avatar.visibility = View.GONE
            video.alpha = 0f
            video.animate().alpha(1f).setDuration(220).start()
        }
        video.setBitmapFrame(b)
    }

    fun setFocused(on: Boolean) {
        if (focused == on) return
        focused = on
        applyRing()
    }

    fun talk(on: Boolean) {
        if (on == speaking) return
        speaking = on
        val s = if (on) 1.09f else 1f
        avatar.animate().scaleX(s).scaleY(s).setDuration(300).setInterpolator(SPRING).start()
        applyRing()
    }

    private fun applyRing() {
        foreground = when {
            speaking -> speakingRing
            focused -> focusedRing
            else -> null
        }
    }
}

/** Adaptive call stage showing Host, Client, and active Screen; tap any tile to focus. */
class CallStage(c: Context, onExpand: (CallTile) -> Unit, onFlipSelf: () -> Unit) : ViewGroup(c) {
    val screen = CallTile(c, Color.parseColor("#7E76F0"), true)
    val peer = CallTile(c, Color.parseColor("#8B9CFF"), false)
    val me = CallTile(c, Color.parseColor("#9FC5FF"), false)
    private var focus: CallTile? = null
    private var selfCamOn = false

    init {
        screen.visibility = View.GONE
        listOf(screen, peer, me).forEach { t ->
            addView(t)
            val tap = { focusOn(if (focus === t) null else t) }
            t.setOnClickListener { tap() }
            t.video.onTap = tap
            t.expand.setOnClickListener { onExpand(t) }
        }
        me.flip.setOnClickListener { onFlipSelf() }
    }

    fun setSelfCamVisible(on: Boolean) {
        selfCamOn = on
        me.flip.visibility = if (on && (focus === me || focus == null)) View.VISIBLE else View.GONE
    }

    private fun animateLayout() {
        if (isLaidOut) {
            TransitionManager.beginDelayedTransition(
                this,
                ChangeBounds().setDuration(360).setInterpolator(SPRING)
            )
        }
        requestLayout()
    }

    fun focusOn(t: CallTile?) {
        focus = t
        listOf(screen, peer, me).forEach {
            it.setFocused(it === t)
            it.expand.visibility = if (it === t && it !== me) View.VISIBLE else View.GONE
        }
        me.flip.visibility = if (selfCamOn && (t === me || t == null)) View.VISIBLE else View.GONE
        animateLayout()
    }

    fun sharing(on: Boolean) {
        if (on == (screen.visibility == View.VISIBLE)) return
        screen.visibility = if (on) View.VISIBLE else View.GONE
        if (on) {
            screen.alpha = 0f; screen.scaleX = 0.88f; screen.scaleY = 0.88f
            screen.animate().alpha(1f).scaleX(1f).scaleY(1f).setDuration(420).setInterpolator(SPRING).start()
        } else {
            screen.frame(null)
            screen.setBadge(null)
        }
        focusOn(if (on) screen else null)
    }

    override fun onMeasure(ws: Int, hs: Int) {
        val w = MeasureSpec.getSize(ws)
        val rawH = MeasureSpec.getSize(hs)
        val h = rawH.coerceAtLeast(context.dp(320))
        setMeasuredDimension(w, h)
        val g = context.dp(8)
        val tiles = listOf(screen, peer, me).filter { it.visibility == View.VISIBLE }
        val big = focus?.takeIf { it in tiles } ?: if (tiles.size == 3) screen else null

        fun put(t: View, x: Int, y: Int, tw: Int, th: Int) {
            t.measure(
                MeasureSpec.makeMeasureSpec(tw.coerceAtLeast(1), MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(th.coerceAtLeast(1), MeasureSpec.EXACTLY)
            )
            t.tag = intArrayOf(x, y)
        }

        if (big == null) {
            val th = (h - g * (tiles.size - 1)) / tiles.size
            tiles.forEachIndexed { i, t -> put(t, 0, i * (th + g), w, th) }
        } else {
            val strip = if (focus == null) (h * 0.40f).toInt() else (h * 0.28f).toInt()
            put(big, 0, 0, w, h - strip - g)
            val rest = tiles - big
            val tw = (w - g * (rest.size - 1)) / rest.size
            rest.forEachIndexed { i, t -> put(t, i * (tw + g), h - strip, tw, strip) }
        }
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        listOf(screen, peer, me).filter { it.visibility == View.VISIBLE }.forEach {
            val at = it.tag as? IntArray ?: return@forEach
            it.layout(at[0], at[1], at[0] + it.measuredWidth, at[1] + it.measuredHeight)
        }
    }
}
