package com.cryptypus.voicelink.ui

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.view.Gravity
import android.view.View
import android.widget.LinearLayout
import android.widget.TextView

enum class DockGlyph {
    MIC, MIC_OFF, HEADPHONES, HEADPHONES_OFF, SPEAKER, EARPIECE,
    CAM, CAM_OFF, FLIP, SHARE, STOP_SHARE, END_CALL, MORE,
    PHONE, GEAR, WAVE, SLIDERS, COPY, PASTE, REFRESH, LOCK,
    WIFI, INFO, CHECK, CHEVRON_DOWN, CHEVRON_RIGHT, CLOSE,
    SUN, MOON, BLUETOOTH, USB, PLAY, SHIELD, PULSE
}

/** Minimalist anti-aliased vector glyph drawn natively with consistent rounded stroke weights. */
class DockGlyphView(context: Context) : View(context) {
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }
    private val path = Path()
    private val rect = RectF()

    var glyph: DockGlyph = DockGlyph.MIC
        set(value) { field = value; invalidate() }
    var tint: Int = 0xFFFFFFFF.toInt()
        set(value) { field = value; invalidate() }
    var strokeScale: Float = 1.0f
        set(value) { field = value; invalidate() }

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        val sz = minOf(w, h)
        val cx = w * 0.5f
        val cy = h * 0.5f
        val u = sz / 24f

        stroke.color = tint
        stroke.strokeWidth = 1.85f * u * strokeScale
        fill.color = tint

        when (glyph) {
            DockGlyph.MIC, DockGlyph.MIC_OFF -> {
                rect.set(cx - 3.1f * u, cy - 8f * u, cx + 3.1f * u, cy + 1f * u)
                canvas.drawRoundRect(rect, 3.1f * u, 3.1f * u, stroke)
                rect.set(cx - 6f * u, cy - 4f * u, cx + 6f * u, cy + 4.5f * u)
                canvas.drawArc(rect, 0f, 180f, false, stroke)
                canvas.drawLine(cx, cy + 4.5f * u, cx, cy + 8f * u, stroke)
                canvas.drawLine(cx - 3.4f * u, cy + 8f * u, cx + 3.4f * u, cy + 8f * u, stroke)
                if (glyph == DockGlyph.MIC_OFF) {
                    canvas.drawLine(cx - 7.5f * u, cy - 7.5f * u, cx + 7.5f * u, cy + 7.5f * u, stroke)
                }
            }
            DockGlyph.HEADPHONES, DockGlyph.HEADPHONES_OFF -> {
                rect.set(cx - 7f * u, cy - 7f * u, cx + 7f * u, cy + 7f * u)
                canvas.drawArc(rect, 180f, 180f, false, stroke)
                rect.set(cx - 8f * u, cy, cx - 4.2f * u, cy + 6.5f * u)
                canvas.drawRoundRect(rect, 1.8f * u, 1.8f * u, stroke)
                rect.set(cx + 4.2f * u, cy, cx + 8f * u, cy + 6.5f * u)
                canvas.drawRoundRect(rect, 1.8f * u, 1.8f * u, stroke)
                if (glyph == DockGlyph.HEADPHONES_OFF) {
                    canvas.drawLine(cx - 7.5f * u, cy - 7.5f * u, cx + 7.5f * u, cy + 7.5f * u, stroke)
                }
            }
            DockGlyph.SPEAKER -> {
                path.reset()
                path.moveTo(cx - 7.5f * u, cy - 2.6f * u)
                path.lineTo(cx - 4f * u, cy - 2.6f * u)
                path.lineTo(cx + 0.5f * u, cy - 6.5f * u)
                path.lineTo(cx + 0.5f * u, cy + 6.5f * u)
                path.lineTo(cx - 4f * u, cy + 2.6f * u)
                path.lineTo(cx - 7.5f * u, cy + 2.6f * u)
                path.close()
                canvas.drawPath(path, stroke)
                rect.set(cx + 0.5f * u, cy - 3.5f * u, cx + 4.5f * u, cy + 3.5f * u)
                canvas.drawArc(rect, -55f, 110f, false, stroke)
                rect.set(cx + 0.5f * u, cy - 6.5f * u, cx + 7.5f * u, cy + 6.5f * u)
                canvas.drawArc(rect, -55f, 110f, false, stroke)
            }
            DockGlyph.EARPIECE -> {
                rect.set(cx - 4.5f * u, cy - 8f * u, cx + 4.5f * u, cy + 8f * u)
                canvas.drawRoundRect(rect, 2f * u, 2f * u, stroke)
                canvas.drawLine(cx - 1.8f * u, cy - 5.2f * u, cx + 1.8f * u, cy - 5.2f * u, stroke)
                canvas.drawCircle(cx, cy + 5.2f * u, 0.9f * u, fill)
            }
            DockGlyph.CAM, DockGlyph.CAM_OFF -> {
                rect.set(cx - 8f * u, cy - 4.8f * u, cx + 3f * u, cy + 4.8f * u)
                canvas.drawRoundRect(rect, 2f * u, 2f * u, stroke)
                path.reset()
                path.moveTo(cx + 3f * u, cy - 1.8f * u)
                path.lineTo(cx + 8f * u, cy - 4.5f * u)
                path.lineTo(cx + 8f * u, cy + 4.5f * u)
                path.lineTo(cx + 3f * u, cy + 1.8f * u)
                path.close()
                canvas.drawPath(path, stroke)
                if (glyph == DockGlyph.CAM_OFF) {
                    canvas.drawLine(cx - 8f * u, cy - 7f * u, cx + 8f * u, cy + 7f * u, stroke)
                }
            }
            DockGlyph.FLIP -> {
                rect.set(cx - 6.5f * u, cy - 6.5f * u, cx + 6.5f * u, cy + 6.5f * u)
                canvas.drawArc(rect, -140f, 120f, false, stroke)
                canvas.drawArc(rect, 40f, 120f, false, stroke)
                canvas.drawLine(cx + 5.2f * u, cy - 5.2f * u, cx + 6.5f * u, cy - 1.5f * u, stroke)
                canvas.drawLine(cx + 2.8f * u, cy - 2.3f * u, cx + 6.5f * u, cy - 1.5f * u, stroke)
                canvas.drawLine(cx - 5.2f * u, cy + 5.2f * u, cx - 6.5f * u, cy + 1.5f * u, stroke)
                canvas.drawLine(cx - 2.8f * u, cy + 2.3f * u, cx - 6.5f * u, cy + 1.5f * u, stroke)
            }
            DockGlyph.SHARE, DockGlyph.STOP_SHARE -> {
                rect.set(cx - 8f * u, cy - 6f * u, cx + 8f * u, cy + 4f * u)
                canvas.drawRoundRect(rect, 2f * u, 2f * u, stroke)
                canvas.drawLine(cx - 4f * u, cy + 7.2f * u, cx + 4f * u, cy + 7.2f * u, stroke)
                canvas.drawLine(cx, cy + 4f * u, cx, cy + 7.2f * u, stroke)
                if (glyph == DockGlyph.SHARE) {
                    canvas.drawLine(cx, cy + 1.5f * u, cx, cy - 3.2f * u, stroke)
                    canvas.drawLine(cx - 2.5f * u, cy - 0.8f * u, cx, cy - 3.2f * u, stroke)
                    canvas.drawLine(cx + 2.5f * u, cy - 0.8f * u, cx, cy - 3.2f * u, stroke)
                } else {
                    rect.set(cx - 2.6f * u, cy - 3.6f * u, cx + 2.6f * u, cy + 1.6f * u)
                    canvas.drawRoundRect(rect, 0.8f * u, 0.8f * u, fill)
                }
            }
            DockGlyph.MORE -> for (i in -1..1) canvas.drawCircle(cx + i * 5.6f * u, cy, 1.6f * u, fill)
            DockGlyph.PHONE -> {
                path.reset()
                path.moveTo(cx - 6.2f * u, cy - 6.8f * u)
                path.lineTo(cx - 3.1f * u, cy - 6.8f * u)
                path.lineTo(cx - 1.6f * u, cy - 2.7f * u)
                path.lineTo(cx - 3.5f * u, cy - 1.3f * u)
                path.quadTo(cx - 1.3f * u, cy + 2.4f * u, cx + 2.1f * u, cy + 4.0f * u)
                path.lineTo(cx + 3.5f * u, cy + 2.1f * u)
                path.lineTo(cx + 7.2f * u, cy + 3.6f * u)
                path.lineTo(cx + 7.0f * u, cy + 6.2f * u)
                path.quadTo(cx + 6.5f * u, cy + 7.5f * u, cx + 4.5f * u, cy + 7.3f * u)
                path.cubicTo(cx - 2.3f * u, cy + 6.4f * u, cx - 7.1f * u, cy + 0.5f * u, cx - 7.5f * u, cy - 4.8f * u)
                path.quadTo(cx - 7.7f * u, cy - 6.8f * u, cx - 6.2f * u, cy - 6.8f * u)
                path.close()
                canvas.drawPath(path, stroke)
            }
            DockGlyph.GEAR -> {
                canvas.drawCircle(cx, cy, 2.5f * u, stroke)
                canvas.drawCircle(cx, cy, 5.8f * u, stroke)
                for (i in 0 until 8) {
                    val a = Math.PI * i / 4.0
                    val cosA = Math.cos(a).toFloat() * u
                    val sinA = Math.sin(a).toFloat() * u
                    canvas.drawLine(cx + 6.1f * cosA, cy + 6.1f * sinA, cx + 8.4f * cosA, cy + 8.4f * sinA, stroke)
                }
            }
            DockGlyph.END_CALL -> {
                rect.set(cx - 8.2f * u, cy - 2.4f * u, cx + 8.2f * u, cy + 8.6f * u)
                canvas.drawArc(rect, 200f, 140f, false, stroke)
                canvas.drawCircle(cx - 7.3f * u, cy + 1.5f * u, 1.4f * u, fill)
                canvas.drawCircle(cx + 7.3f * u, cy + 1.5f * u, 1.4f * u, fill)
            }
            DockGlyph.WAVE -> {
                val ys = floatArrayOf(3.0f, 6.2f, 8.2f, 5.2f, 2.8f)
                val xs = floatArrayOf(-7.2f, -3.6f, 0f, 3.6f, 7.2f)
                for (i in ys.indices) {
                    canvas.drawLine(cx + xs[i] * u, cy - ys[i] * u, cx + xs[i] * u, cy + ys[i] * u, stroke)
                }
            }
            DockGlyph.SLIDERS -> {
                val cols = floatArrayOf(-6f, 0f, 6f)
                val knobs = floatArrayOf(-2.5f, 3.2f, -1.0f)
                for (i in cols.indices) {
                    val x = cx + cols[i] * u
                    val ky = cy + knobs[i] * u
                    canvas.drawLine(x, cy - 7.5f * u, x, ky - 2.1f * u, stroke)
                    canvas.drawLine(x, ky + 2.1f * u, x, cy + 7.5f * u, stroke)
                    canvas.drawCircle(x, ky, 2.1f * u, stroke)
                }
            }
            DockGlyph.COPY -> {
                rect.set(cx - 3.0f * u, cy - 3.0f * u, cx + 7.0f * u, cy + 7.5f * u)
                canvas.drawRoundRect(rect, 1.8f * u, 1.8f * u, stroke)
                path.reset()
                path.moveTo(cx - 3.0f * u, cy + 3.0f * u)
                path.lineTo(cx - 6.0f * u, cy + 3.0f * u)
                path.quadTo(cx - 7.2f * u, cy + 3.0f * u, cx - 7.2f * u, cy + 1.8f * u)
                path.lineTo(cx - 7.2f * u, cy - 6.2f * u)
                path.quadTo(cx - 7.2f * u, cy - 7.4f * u, cx - 6.0f * u, cy - 7.4f * u)
                path.lineTo(cx + 1.8f * u, cy - 7.4f * u)
                path.quadTo(cx + 3.0f * u, cy - 7.4f * u, cx + 3.0f * u, cy - 6.0f * u)
                path.lineTo(cx + 3.0f * u, cy - 3.0f * u)
                canvas.drawPath(path, stroke)
            }
            DockGlyph.PASTE -> {
                rect.set(cx - 6.2f * u, cy - 5.2f * u, cx + 6.2f * u, cy + 7.6f * u)
                canvas.drawRoundRect(rect, 2f * u, 2f * u, stroke)
                rect.set(cx - 2.8f * u, cy - 7.8f * u, cx + 2.8f * u, cy - 3.4f * u)
                canvas.drawRoundRect(rect, 1.3f * u, 1.3f * u, stroke)
            }
            DockGlyph.REFRESH -> {
                rect.set(cx - 6.8f * u, cy - 6.8f * u, cx + 6.8f * u, cy + 6.8f * u)
                canvas.drawArc(rect, -60f, 300f, false, stroke)
                canvas.drawLine(cx + 4.0f * u, cy - 7.5f * u, cx + 6.8f * u, cy - 4.4f * u, stroke)
                canvas.drawLine(cx + 3.6f * u, cy - 3.6f * u, cx + 6.8f * u, cy - 4.4f * u, stroke)
            }
            DockGlyph.LOCK -> {
                rect.set(cx - 6.2f * u, cy - 1.2f * u, cx + 6.2f * u, cy + 7.6f * u)
                canvas.drawRoundRect(rect, 2f * u, 2f * u, stroke)
                rect.set(cx - 3.8f * u, cy - 7.4f * u, cx + 3.8f * u, cy + 2.0f * u)
                canvas.drawArc(rect, 180f, 180f, false, stroke)
                canvas.drawCircle(cx, cy + 3.2f * u, 1.2f * u, fill)
            }
            DockGlyph.SHIELD -> {
                path.reset()
                path.moveTo(cx, cy - 8f * u)
                path.lineTo(cx + 6.8f * u, cy - 5.2f * u)
                path.lineTo(cx + 6.8f * u, cy + 0.6f * u)
                path.cubicTo(cx + 6.8f * u, cy + 5.0f * u, cx + 3.4f * u, cy + 7.4f * u, cx, cy + 8.6f * u)
                path.cubicTo(cx - 3.4f * u, cy + 7.4f * u, cx - 6.8f * u, cy + 5.0f * u, cx - 6.8f * u, cy + 0.6f * u)
                path.lineTo(cx - 6.8f * u, cy - 5.2f * u)
                path.close()
                canvas.drawPath(path, stroke)
            }
            DockGlyph.WIFI -> {
                canvas.drawCircle(cx, cy + 5.8f * u, 1.3f * u, fill)
                for (rad in floatArrayOf(4.2f, 7.6f, 11.0f)) {
                    rect.set(cx - rad * u, cy + 5.8f * u - rad * u, cx + rad * u, cy + 5.8f * u + rad * u)
                    canvas.drawArc(rect, 225f, 90f, false, stroke)
                }
            }
            DockGlyph.INFO -> {
                canvas.drawCircle(cx, cy, 7.6f * u, stroke)
                canvas.drawCircle(cx, cy - 3.2f * u, 1.0f * u, fill)
                canvas.drawLine(cx, cy - 0.3f * u, cx, cy + 4.4f * u, stroke)
            }
            DockGlyph.CHECK -> {
                path.reset()
                path.moveTo(cx - 6.2f * u, cy + 0.2f * u)
                path.lineTo(cx - 1.6f * u, cy + 4.8f * u)
                path.lineTo(cx + 6.8f * u, cy - 4.4f * u)
                canvas.drawPath(path, stroke)
            }
            DockGlyph.CHEVRON_DOWN -> {
                path.reset()
                path.moveTo(cx - 5.2f * u, cy - 2.2f * u)
                path.lineTo(cx, cy + 3.0f * u)
                path.lineTo(cx + 5.2f * u, cy - 2.2f * u)
                canvas.drawPath(path, stroke)
            }
            DockGlyph.CHEVRON_RIGHT -> {
                path.reset()
                path.moveTo(cx - 2.2f * u, cy - 5.2f * u)
                path.lineTo(cx + 3.0f * u, cy)
                path.lineTo(cx - 2.2f * u, cy + 5.2f * u)
                canvas.drawPath(path, stroke)
            }
            DockGlyph.CLOSE -> {
                canvas.drawLine(cx - 5.2f * u, cy - 5.2f * u, cx + 5.2f * u, cy + 5.2f * u, stroke)
                canvas.drawLine(cx + 5.2f * u, cy - 5.2f * u, cx - 5.2f * u, cy + 5.2f * u, stroke)
            }
            DockGlyph.SUN -> {
                canvas.drawCircle(cx, cy, 3.6f * u, stroke)
                for (i in 0 until 8) {
                    val a = Math.PI * i / 4.0
                    val cosA = Math.cos(a).toFloat() * u
                    val sinA = Math.sin(a).toFloat() * u
                    canvas.drawLine(cx + 5.8f * cosA, cy + 5.8f * sinA, cx + 8.0f * cosA, cy + 8.0f * sinA, stroke)
                }
            }
            DockGlyph.MOON -> {
                path.reset()
                rect.set(cx - 6.6f * u, cy - 6.6f * u, cx + 6.6f * u, cy + 6.6f * u)
                path.addArc(rect, 45f, 250f)
                path.quadTo(cx - 0.5f * u, cy + 1.5f * u, cx + 4.7f * u, cy + 4.7f * u)
                canvas.drawPath(path, stroke)
            }
            DockGlyph.BLUETOOTH -> {
                path.reset()
                path.moveTo(cx - 3.6f * u, cy - 4.0f * u)
                path.lineTo(cx + 4.2f * u, cy + 3.6f * u)
                path.lineTo(cx, cy + 7.6f * u)
                path.lineTo(cx, cy - 7.6f * u)
                path.lineTo(cx + 4.2f * u, cy - 3.6f * u)
                path.lineTo(cx - 3.6f * u, cy + 4.0f * u)
                canvas.drawPath(path, stroke)
            }
            DockGlyph.USB -> {
                canvas.drawLine(cx, cy + 6.5f * u, cx, cy - 6.2f * u, stroke)
                canvas.drawCircle(cx, cy + 6.6f * u, 1.5f * u, fill)
                canvas.drawLine(cx - 2.2f * u, cy - 4.0f * u, cx, cy - 7.2f * u, stroke)
                canvas.drawLine(cx + 2.2f * u, cy - 4.0f * u, cx, cy - 7.2f * u, stroke)
                canvas.drawLine(cx, cy + 1.8f * u, cx - 4.4f * u, cy - 1.8f * u, stroke)
                canvas.drawLine(cx, cy + 0.2f * u, cx + 4.4f * u, cy - 2.4f * u, stroke)
                canvas.drawCircle(cx - 4.6f * u, cy - 2.2f * u, 1.1f * u, fill)
                canvas.drawCircle(cx + 4.6f * u, cy - 2.8f * u, 1.1f * u, fill)
            }
            DockGlyph.PLAY -> {
                path.reset()
                path.moveTo(cx - 4.5f * u, cy - 6.2f * u)
                path.lineTo(cx + 6.2f * u, cy)
                path.lineTo(cx - 4.5f * u, cy + 6.2f * u)
                path.close()
                canvas.drawPath(path, stroke)
            }
            DockGlyph.PULSE -> {
                path.reset()
                path.moveTo(cx - 8.2f * u, cy)
                path.lineTo(cx - 4.6f * u, cy)
                path.lineTo(cx - 2.2f * u, cy - 6.0f * u)
                path.lineTo(cx + 1.8f * u, cy + 6.0f * u)
                path.lineTo(cx + 4.4f * u, cy)
                path.lineTo(cx + 8.2f * u, cy)
                canvas.drawPath(path, stroke)
            }
        }
    }
}

/** Crisp circular liquid-glass call action button + non-wrapping single-line caption. */
class DockActionView(
    context: Context,
    label: String,
    circleSizeDp: Int = 52,
    onClick: () -> Unit
) : LinearLayout(context) {
    val circle: LinearLayout
    val glyphView: DockGlyphView
    val caption: TextView

    init {
        orientation = VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
        isClickable = true
        isFocusable = true
        setOnClickListener { onClick() }
        pressable(scaleDown = 0.92f, haptic = true)

        circle = LinearLayout(context).apply { gravity = Gravity.CENTER }
        glyphView = DockGlyphView(context)
        val iconDp = (circleSizeDp * 0.42f).toInt().coerceAtLeast(18)
        circle.addView(glyphView, LayoutParams(context.dp(iconDp), context.dp(iconDp)))
        addView(circle, LayoutParams(context.dp(circleSizeDp), context.dp(circleSizeDp)))

        caption = TextView(context).apply {
            text = label
            textSize = 11f
            maxLines = 1
            isSingleLine = true
            typeface = Typeface.DEFAULT_BOLD
            gravity = Gravity.CENTER
        }
        val capLp = LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT).apply {
            topMargin = context.dp(5)
        }
        addView(caption, capLp)
    }

    fun applyStyle(
        glyph: DockGlyph,
        label: String,
        circleFill: Int,
        circleStroke: Int,
        iconTint: Int,
        captionColor: Int,
        isDark: Boolean = true
    ) {
        glyphView.glyph = glyph
        glyphView.tint = iconTint
        circle.background = context.glass(circleFill, 28f, circleStroke, isDark = isDark)
        caption.text = label
        caption.setTextColor(captionColor)
    }
}
