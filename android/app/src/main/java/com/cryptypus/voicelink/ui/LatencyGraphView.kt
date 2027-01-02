package com.cryptypus.voicelink.ui

import android.content.Context
import android.graphics.Canvas
import android.graphics.DashPathEffect
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Shader
import android.view.View

/** Zero-allocation smoothed RTT sparkline with subtle area fill, reference guides, and live tip dot. */
class LatencyGraphView(context: Context, private val palette: VlkPalette) : View(context) {
    private val capacity = 60
    private val samples = FloatArray(capacity)
    private var count = 0
    private var writeIdx = 0

    private val linePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = context.dpF(2.1f)
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
        color = palette.accent
    }
    private val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val tipPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
        color = palette.cyan
    }
    private val tipHaloPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
        color = withAlpha(palette.cyan, 0x44)
    }
    private val guidePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = context.dpF(1f)
        color = if (palette.isDark) 0x22FFFFFF else 0x1E0F172A
        pathEffect = DashPathEffect(floatArrayOf(context.dpF(4f), context.dpF(4f)), 0f)
    }
    private val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = palette.textMuted
        textSize = context.dpF(9.5f)
    }
    private val linePath = Path()
    private val fillPath = Path()
    private var lastGradientH = 0

    fun pushSample(rttMs: Float) {
        if (!rttMs.isFinite() || rttMs < 0f) return
        samples[writeIdx] = rttMs
        writeIdx = (writeIdx + 1) % capacity
        if (count < capacity) count++
        if (visibility == View.VISIBLE && isAttachedToWindow) postInvalidateOnAnimation()
    }

    fun clear() {
        count = 0
        writeIdx = 0
        invalidate()
    }

    fun avgMs(): Float {
        if (count == 0) return 0f
        var s = 0f
        for (i in 0 until count) s += samples[i]
        return s / count
    }

    fun maxMs(): Float {
        var m = 0f
        for (i in 0 until count) if (samples[i] > m) m = samples[i]
        return m
    }

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f) return

        val padTop = context.dpF(14f)
        val padBot = context.dpF(8f)
        val plotH = (h - padTop - padBot).coerceAtLeast(1f)
        val maxVal = maxOf(60f, maxMs() * 1.18f)

        if (lastGradientH != height) {
            lastGradientH = height
            fillPaint.shader = LinearGradient(
                0f, padTop, 0f, h,
                withAlpha(palette.accent, if (palette.isDark) 0x52 else 0x38),
                0x00000000,
                Shader.TileMode.CLAMP
            )
        }

        for (ref in floatArrayOf(10f, 50f)) {
            val y = padTop + plotH * (1f - (ref / maxVal).coerceIn(0f, 1f))
            canvas.drawLine(0f, y, w, y, guidePaint)
            canvas.drawText("${ref.toInt()} ms", w - context.dpF(34f), y - context.dpF(3f), textPaint)
        }

        if (count < 2) return
        linePath.reset()
        fillPath.reset()
        val stepX = (w - context.dpF(6f)) / (capacity - 1).coerceAtLeast(1)
        val startOffset = capacity - count
        val startIdx = if (count == capacity) writeIdx else 0
        var prevX = 0f
        var prevY = 0f
        var lastX = 0f
        var lastY = 0f

        for (i in 0 until count) {
            val v = samples[(startIdx + i) % capacity]
            val x = (startOffset + i) * stepX
            val y = padTop + plotH * (1f - (v / maxVal).coerceIn(0f, 1f))
            if (i == 0) {
                linePath.moveTo(x, y)
                fillPath.moveTo(x, h)
                fillPath.lineTo(x, y)
            } else {
                val midX = (prevX + x) * 0.5f
                linePath.quadTo(prevX, prevY, midX, (prevY + y) * 0.5f)
                fillPath.quadTo(prevX, prevY, midX, (prevY + y) * 0.5f)
            }
            prevX = x
            prevY = y
            lastX = x
            lastY = y
        }
        linePath.lineTo(lastX, lastY)
        fillPath.lineTo(lastX, lastY)
        fillPath.lineTo(lastX, h)
        fillPath.close()

        canvas.drawPath(fillPath, fillPaint)
        canvas.drawPath(linePath, linePaint)
        canvas.drawCircle(lastX, lastY, context.dpF(6f), tipHaloPaint)
        canvas.drawCircle(lastX, lastY, context.dpF(3f), tipPaint)
    }
}
