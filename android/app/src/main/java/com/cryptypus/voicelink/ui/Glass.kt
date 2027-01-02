package com.cryptypus.voicelink.ui

import android.app.Dialog
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ColorFilter
import android.graphics.LinearGradient
import android.graphics.Outline
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.RadialGradient
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.drawable.Drawable
import android.os.Build
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.view.animation.DecelerateInterpolator
import android.widget.FrameLayout
import kotlin.math.cos
import kotlin.math.sin

fun withAlpha(c: Int, a: Int): Int = (c and 0x00FFFFFF) or (a.coerceIn(0, 255) shl 24)

/**
 * Refined smoked liquid-glass surface:
 * - Soft continuous top-to-bottom tint gradient (no harsh horizontal cut line).
 * - Whisper-thin diagonal specular hairline rim so nested glass never feels busy.
 * - Zero allocations in draw(); shaders rebuild only on bounds change.
 */
class GlassDrawable(
    private val fill: Int,
    private val radiusPx: Float,
    private val edge: Int,
    private val strokePx: Float,
    private val isDark: Boolean = true,
    private val topSheen: Boolean = true
) : Drawable() {
    private val bodyPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val sheenPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val rimPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = strokePx
    }
    private val rect = RectF()

    override fun onBoundsChange(b: Rect) {
        if (b.width() <= 0 || b.height() <= 0) return
        rect.set(b)
        rect.inset(strokePx * 0.5f, strokePx * 0.5f)

        val a = fill ushr 24
        if (fill != 0 && a > 0) {
            val topA = (a * 1.12f).toInt().coerceIn(0, 255)
            val botA = (a * 0.86f).toInt().coerceIn(0, 255)
            bodyPaint.shader = LinearGradient(
                rect.left, rect.top, rect.left, rect.bottom,
                withAlpha(fill, topA),
                withAlpha(fill, botA),
                Shader.TileMode.CLAMP
            )
        } else {
            bodyPaint.shader = null
        }

        if (topSheen && fill != 0 && a > 0) {
            // Smooth full-height diagonal mist reflection (fades invisibly to zero — no step!).
            sheenPaint.shader = LinearGradient(
                rect.left, rect.top, rect.right * 0.65f, rect.bottom,
                intArrayOf(
                    withAlpha(Color.WHITE, if (isDark) 0x13 else 0x50),
                    withAlpha(Color.WHITE, if (isDark) 0x05 else 0x18),
                    0x00FFFFFF
                ),
                floatArrayOf(0f, 0.36f, 0.78f),
                Shader.TileMode.CLAMP
            )
        } else {
            sheenPaint.shader = null
        }

        if (edge != 0) {
            val edgeA = edge ushr 24
            val hi = (edgeA * 1.15f).toInt().coerceIn(0, 255)
            val lo = (edgeA * 0.42f).toInt().coerceIn(0, 255)
            rimPaint.shader = LinearGradient(
                rect.left, rect.top, rect.right, rect.bottom,
                intArrayOf(
                    withAlpha(edge, hi),
                    withAlpha(edge, lo),
                    withAlpha(edge, (edgeA * 0.70f).toInt().coerceIn(0, 255))
                ),
                floatArrayOf(0f, 0.50f, 1f),
                Shader.TileMode.CLAMP
            )
        } else {
            rimPaint.shader = null
        }
    }

    override fun draw(canvas: Canvas) {
        if (rect.width() <= 0f || rect.height() <= 0f) return
        val r = minOf(radiusPx, rect.height() * 0.5f)
        if (fill != 0 && (fill ushr 24) > 0) {
            canvas.drawRoundRect(rect, r, r, bodyPaint)
            if (topSheen && sheenPaint.shader != null) {
                canvas.drawRoundRect(rect, r, r, sheenPaint)
            }
        }
        if (edge != 0 && (edge ushr 24) > 0) {
            canvas.drawRoundRect(rect, r, r, rimPaint)
        }
    }

    override fun getOutline(outline: Outline) {
        outline.setRoundRect(bounds, minOf(radiusPx, bounds.height() * 0.5f))
        outline.alpha = 0.45f
    }

    override fun setAlpha(alpha: Int) {}
    override fun setColorFilter(colorFilter: ColorFilter?) {}
    @Deprecated("Deprecated in Java")
    override fun getOpacity(): Int = PixelFormat.TRANSLUCENT
}

fun Context.glass(
    fill: Int,
    radiusDp: Float,
    edge: Int = 0,
    isDark: Boolean = true,
    strokeDp: Float = 0.75f,
    topSheen: Boolean = true
): GlassDrawable = GlassDrawable(fill, dpF(radiusDp), edge, dpF(strokeDp), isDark, topSheen)

/**
 * Minimalist transparent liquid-glass orb call button — zero green fill.
 * Frosted crystal body with soft periwinkle-pearl refraction sheen and delicate breathing halo.
 */
class LiquidCallButton(
    context: Context,
    private var palette: VlkPalette,
    onClick: () -> Unit
) : FrameLayout(context) {
    private val bodyPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val sheenPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val causticPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = context.dpF(1.0f)
    }
    private val rimPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = context.dpF(1.1f)
    }
    private val glyphView = DockGlyphView(context).apply {
        glyph = DockGlyph.PHONE
        strokeScale = 0.85f
    }
    private val sheenRect = RectF()
    private var pulsePhase = 0f
    private var pressedFactor = 0f
    private var activePulse = false
    private var activeTint = 0

    private val pulseTick = object : Runnable {
        override fun run() {
            if (!isAttachedToWindow || visibility != View.VISIBLE) return
            pulsePhase = (pulsePhase + 0.028f) % (Math.PI * 2.0).toFloat()
            invalidate()
            postOnAnimation(this)
        }
    }

    init {
        setWillNotDraw(false)
        isClickable = true
        isFocusable = true
        contentDescription = "Start call"
        updatePalette(palette)
        addView(glyphView, LayoutParams(context.dp(27), context.dp(27), Gravity.CENTER))
        setOnClickListener {
            performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
            onClick()
        }
        setOnTouchListener { v, e ->
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    pressedFactor = 1f
                    v.animate().scaleX(0.92f).scaleY(0.92f).setDuration(85L)
                        .setInterpolator(DecelerateInterpolator()).start()
                    invalidate()
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    pressedFactor = 0f
                    v.animate().scaleX(1f).scaleY(1f).setDuration(300L)
                        .setInterpolator(SPRING).start()
                    invalidate()
                }
            }
            false
        }
    }

    fun updatePalette(p: VlkPalette) {
        palette = p
        glyphView.tint = if (activeTint != 0) activeTint else p.textPrimary
        rebuildShaders(width, height)
        invalidate()
    }

    fun setPulsing(on: Boolean) {
        if (activePulse == on) return
        activePulse = on
        removeCallbacks(pulseTick)
        if (on && isAttachedToWindow) postOnAnimation(pulseTick)
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        rebuildShaders(w, h)
    }

    private fun rebuildShaders(w: Int, h: Int) {
        if (w <= 0 || h <= 0) return
        val cx = w * 0.5f
        val cy = h * 0.5f
        val r = minOf(w, h) * 0.5f - context.dpF(4f)
        val tint = if (activeTint != 0) activeTint else palette.accent

        bodyPaint.shader = RadialGradient(
            cx - r * 0.28f, cy - r * 0.34f, r * 1.45f,
            intArrayOf(
                withAlpha(Color.WHITE, if (palette.isDark) 0x2E else 0xEA),
                withAlpha(tint, if (palette.isDark) 0x1D else 0x18),
                withAlpha(if (palette.isDark) 0xFF151520.toInt() else Color.WHITE, if (palette.isDark) 0x58 else 0x90)
            ),
            floatArrayOf(0f, 0.58f, 1f),
            Shader.TileMode.CLAMP
        )

        sheenRect.set(cx - r * 0.62f, cy - r * 0.80f, cx + r * 0.62f, cy - r * 0.08f)
        sheenPaint.shader = LinearGradient(
            cx, sheenRect.top, cx, sheenRect.bottom,
            withAlpha(Color.WHITE, if (palette.isDark) 0x36 else 0xD0),
            0x00FFFFFF,
            Shader.TileMode.CLAMP
        )

        rimPaint.shader = LinearGradient(
            cx - r, cy - r, cx + r, cy + r,
            intArrayOf(
                withAlpha(Color.WHITE, if (palette.isDark) 0x88 else 0xF0),
                withAlpha(tint, if (palette.isDark) 0x4E else 0x48),
                withAlpha(Color.WHITE, if (palette.isDark) 0x16 else 0x60),
                withAlpha(tint, if (palette.isDark) 0x60 else 0x55)
            ),
            floatArrayOf(0f, 0.38f, 0.72f, 1f),
            Shader.TileMode.CLAMP
        )
    }

    override fun onDraw(canvas: Canvas) {
        val cx = width * 0.5f
        val cy = height * 0.5f
        val r = minOf(width, height) * 0.5f - context.dpF(4f)
        if (r <= 2f) return

        val breathe = 0.5f + 0.5f * sin(pulsePhase.toDouble()).toFloat()
        val haloAlpha = if (activePulse) (0x18 + (breathe * 0x20).toInt()) else if (pressedFactor > 0f) 0x2E else 0x12
        val tint = if (activeTint != 0) activeTint else palette.accent
        causticPaint.color = withAlpha(tint, haloAlpha)
        canvas.drawCircle(cx, cy, r + context.dpF(if (activePulse) 1.2f + breathe * 2.4f else 1.8f), causticPaint)

        canvas.drawCircle(cx, cy, r, bodyPaint)
        canvas.drawOval(sheenRect, sheenPaint)
        canvas.drawCircle(cx, cy, r, rimPaint)
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        if (activePulse) postOnAnimation(pulseTick)
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(pulseTick)
        super.onDetachedFromWindow()
    }
}

/**
 * Serene velvet graphite (dark) / pearl alabaster (light) backdrop with 3 soft drifting
 * lavender, periwinkle, and warm mauve glows — zero muddy green screen wash when live!
 */
class AmbientBackdropView(context: Context, private var palette: VlkPalette) : View(context) {
    private val g1 = Paint(Paint.DITHER_FLAG)
    private val g2 = Paint(Paint.DITHER_FLAG)
    private val g3 = Paint(Paint.DITHER_FLAG)
    private var phase = 0f
    private var running = false
    private var cachedW = 0
    private var cachedH = 0
    private var cachedDark = palette.isDark

    private val drift = object : Runnable {
        override fun run() {
            if (!running || !isAttachedToWindow) return
            phase = (phase + 0.006f) % (Math.PI * 2.0).toFloat()
            invalidate()
            postDelayed(this, 40L) // ~25 fps dreamy drift, ~0% GPU cost
        }
    }

    fun updatePalette(p: VlkPalette) {
        palette = p
        rebuildShaders(width, height)
        invalidate()
    }

    /** Kept for call-site compatibility; backdrop stays serene without green tint wash. */
    fun setLiveState(@Suppress("UNUSED_PARAMETER") live: Boolean) {}

    fun setAnimating(on: Boolean) {
        if (running == on) return
        running = on
        removeCallbacks(drift)
        if (on && isAttachedToWindow) post(drift)
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        rebuildShaders(w, h)
    }

    private fun rebuildShaders(w: Int, h: Int) {
        if (w <= 0 || h <= 0) return
        cachedW = w
        cachedH = h
        cachedDark = palette.isDark
        val c1 = if (palette.isDark) 0xFF7B6DF2.toInt() else 0xFFD9D5FA.toInt() // soft lavender-indigo
        val c2 = if (palette.isDark) 0xFF5D83E8.toInt() else 0xFFD3E4FB.toInt() // calm periwinkle mist
        val c3 = if (palette.isDark) 0xFFB86B9E.toInt() else 0xFFF2DCEA.toInt() // delicate warm mauve

        g1.shader = RadialGradient(0f, 0f, w * 1.02f, withAlpha(c1, if (palette.isDark) 0x2B else 0x70), 0, Shader.TileMode.CLAMP)
        g2.shader = RadialGradient(0f, 0f, w * 0.96f, withAlpha(c2, if (palette.isDark) 0x24 else 0x65), 0, Shader.TileMode.CLAMP)
        g3.shader = RadialGradient(0f, 0f, w * 0.80f, withAlpha(c3, if (palette.isDark) 0x1A else 0x55), 0, Shader.TileMode.CLAMP)
    }

    override fun onDraw(canvas: Canvas) {
        canvas.drawColor(palette.canvasBg)
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f) return
        if (cachedW != width || cachedH != height || cachedDark != palette.isDark) {
            rebuildShaders(width, height)
        }
        val px = sin(phase.toDouble()).toFloat()
        val py = cos(phase.toDouble() * 0.78).toFloat()

        canvas.save()
        canvas.translate(w * (0.12f + 0.07f * px), h * (0.10f + 0.04f * py))
        canvas.drawCircle(0f, 0f, w * 1.02f, g1)
        canvas.restore()

        canvas.save()
        canvas.translate(w * (0.90f - 0.06f * py), h * (0.78f + 0.05f * px))
        canvas.drawCircle(0f, 0f, w * 0.96f, g2)
        canvas.restore()

        canvas.save()
        canvas.translate(w * (0.82f + 0.05f * px), h * (0.34f - 0.05f * py))
        canvas.drawCircle(0f, 0f, w * 0.80f, g3)
        canvas.restore()
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        if (running) post(drift)
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(drift)
        super.onDetachedFromWindow()
    }
}

/** Springy press feedback that keeps normal click handling intact. */
fun View.pressable(scaleDown: Float = 0.955f, haptic: Boolean = false) {
    setOnTouchListener { v, e ->
        val down = e.actionMasked == MotionEvent.ACTION_DOWN
        if (down && haptic) v.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
        if (down || e.actionMasked == MotionEvent.ACTION_UP || e.actionMasked == MotionEvent.ACTION_CANCEL) {
            v.animate()
                .scaleX(if (down) scaleDown else 1f)
                .scaleY(if (down) scaleDown else 1f)
                .setDuration(if (down) 75L else 210L)
                .setInterpolator(if (down) DecelerateInterpolator() else SPRING)
                .start()
        }
        false
    }
}

/** Real frosted window backdrop blur on Android 12+ (API 31+) with gentle dim fallback. */
fun Dialog.applyGlassBlur(isDark: Boolean, blurRadiusPx: Int = 52) {
    window?.let { w ->
        w.addFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND)
        w.setDimAmount(if (isDark) 0.38f else 0.22f)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            w.addFlags(WindowManager.LayoutParams.FLAG_BLUR_BEHIND)
            val lp = w.attributes
            lp.blurBehindRadius = blurRadiusPx
            w.attributes = lp
        }
    }
}
