package com.cryptypus.voicelink.ui

import android.content.Context
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Shader
import android.view.View
import kotlin.math.abs

/**
 * Zero-allocation mirrored audio activity visualizer driven by real DSP scope samples
 * or live call VU levels. Smooth decay + soft idle baseline so the Studio card always feels alive.
 */
class WaveformScopeView(context: Context, private val palette: VlkPalette) : View(context) {
    private val barCount = 36
    private val levels = FloatArray(barCount)
    private val targets = FloatArray(barCount)
    private val rawScope = FloatArray(96)
    private val barRect = RectF()
    private val barPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val linePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        strokeWidth = context.dpF(1f)
        color = withAlpha(palette.textMuted, 0x33)
    }
    private var lastW = 0
    private var animating = false

    private val frameTick = object : Runnable {
        override fun run() {
            if (!isAttachedToWindow || visibility != View.VISIBLE) {
                animating = false
                return
            }
            var moving = false
            for (i in 0 until barCount) {
                val diff = targets[i] - levels[i]
                val rate = if (diff > 0f) 0.45f else 0.14f
                levels[i] += diff * rate
                if (abs(diff) > 0.004f) moving = true
            }
            invalidate()
            if (moving) postOnAnimation(this) else animating = false
        }
    }

    fun updateFromScope(copyInto: (FloatArray) -> Int, fallbackVu: Float = 0f) {
        val n = copyInto(rawScope)
        var maxSample = 0f
        for (i in 0 until n) if (rawScope[i] > maxSample) maxSample = rawScope[i]
        if (maxSample > 0.004f && n > 0) {
            val step = n.toFloat() / barCount
            for (i in 0 until barCount) {
                val start = (i * step).toInt()
                val end = ((i + 1) * step).toInt().coerceAtLeast(start + 1).coerceAtMost(n)
                var peak = 0f
                for (j in start until end) if (rawScope[j] > peak) peak = rawScope[j]
                targets[i] = peak.coerceIn(0f, 1f)
            }
        } else {
            val vu = fallbackVu.coerceIn(0f, 1f)
            val now = (System.currentTimeMillis() % 10000L) / 1000f
            for (i in 0 until barCount) {
                val centerWeight = 1f - abs((i - (barCount - 1) * 0.5f) / (barCount * 0.5f))
                val wave = 0.55f + 0.45f * kotlin.math.sin((now * 7.5f + i * 0.55f).toDouble()).toFloat()
                targets[i] = (vu * (0.35f + 0.65f * centerWeight) * wave).coerceIn(0f, 1f)
            }
        }
        kick()
    }

    private fun kick() {
        if (!animating && isAttachedToWindow && visibility == View.VISIBLE) {
            animating = true
            postOnAnimation(frameTick)
        }
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        if (w > 0 && w != lastW) {
            lastW = w
            barPaint.shader = LinearGradient(
                0f, 0f, w.toFloat(), 0f,
                intArrayOf(palette.accent, palette.cyan, if (palette.isDark) 0xFFB89EFF.toInt() else 0xFF7B6DF2.toInt()),
                floatArrayOf(0f, 0.52f, 1f),
                Shader.TileMode.CLAMP
            )
        }
    }

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f) return
        val cy = h * 0.5f
        canvas.drawLine(0f, cy, w, cy, linePaint)

        val gap = context.dpF(3f)
        val totalGap = gap * (barCount - 1)
        val bw = ((w - totalGap) / barCount).coerceAtLeast(context.dpF(2f))
        val minHalf = context.dpF(1.6f)
        val maxHalf = (h * 0.46f).coerceAtLeast(minHalf)
        val radius = bw * 0.5f

        for (i in 0 until barCount) {
            val x = i * (bw + gap)
            val half = minHalf + levels[i] * (maxHalf - minHalf)
            barRect.set(x, cy - half, x + bw, cy + half)
            canvas.drawRoundRect(barRect, radius, radius, barPaint)
        }
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(frameTick)
        animating = false
        super.onDetachedFromWindow()
    }
}
