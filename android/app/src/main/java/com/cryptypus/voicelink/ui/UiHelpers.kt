package com.cryptypus.voicelink.ui

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.text.InputType
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.SeekBar
import android.widget.TextView
import kotlin.math.abs

fun Context.dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()
fun Context.dpF(value: Float): Float = value * resources.displayMetrics.density

fun Context.roundedBg(fill: Int, radiusDp: Int, strokeColor: Int = 0, strokeDp: Int = 0): GradientDrawable =
    GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE
        cornerRadius = dpF(radiusDp.toFloat())
        setColor(fill)
        if (strokeDp > 0 && strokeColor != 0) {
            setStroke(dp(strokeDp), strokeColor)
        }
    }

fun Context.makeCard(p: VlkPalette, padDp: Int = 16, radiusDp: Int = 22): LinearLayout =
    LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = glass(p.cardBg, radiusDp.toFloat(), p.border, isDark = p.isDark, strokeDp = 0.7f)
        val pad = dp(padDp)
        setPadding(pad, pad, pad, pad)
    }

fun Context.makeRow(gravity: Int = Gravity.CENTER_VERTICAL): LinearLayout =
    LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        this.gravity = gravity
    }

fun Context.makeText(
    text: String,
    color: Int,
    sizeSp: Float = 13f,
    bold: Boolean = false,
    mono: Boolean = false
): TextView = TextView(this).apply {
    this.text = text
    setTextColor(color)
    textSize = sizeSp
    typeface = when {
        mono && bold -> Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        mono -> Typeface.MONOSPACE
        bold -> Typeface.DEFAULT_BOLD
        else -> Typeface.DEFAULT
    }
}

fun Context.makeButton(
    text: String,
    fill: Int,
    textColor: Int,
    strokeColor: Int = 0,
    radiusDp: Int = 16,
    padHDp: Int = 14,
    padVDp: Int = 10,
    sizeSp: Float = 13f,
    isDark: Boolean = true,
    onClick: () -> Unit
): TextView = TextView(this).apply {
    this.text = text
    setTextColor(textColor)
    textSize = sizeSp
    typeface = Typeface.DEFAULT_BOLD
    gravity = Gravity.CENTER
    maxLines = 1
    isSingleLine = true
    background = glass(fill, radiusDp.toFloat(), strokeColor, isDark = isDark, strokeDp = 0.65f, topSheen = false)
    setPadding(dp(padHDp), dp(padVDp), dp(padHDp), dp(padVDp))
    isClickable = true
    isFocusable = true
    setOnClickListener { onClick() }
    pressable(haptic = true)
}

fun Context.makeInput(
    p: VlkPalette,
    hint: String,
    initial: String = "",
    password: Boolean = false,
    numeric: Boolean = false,
    mono: Boolean = false
): EditText = EditText(this).apply {
    this.hint = hint
    setText(initial)
    setTextColor(p.textPrimary)
    setHintTextColor(p.textMuted)
    textSize = 14f
    isSingleLine = true
    if (mono) typeface = Typeface.MONOSPACE
    background = glass(p.inputBg, 14f, 0, isDark = p.isDark, topSheen = false)
    setPadding(dp(13), dp(11), dp(13), dp(11))
    inputType = when {
        password -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
        numeric -> InputType.TYPE_CLASS_NUMBER
        else -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
    }
}

/** Smooth pill-style glass toggle switch with spring-animated thumb. */
class GlassSwitch(
    context: Context,
    private val palette: VlkPalette,
    initial: Boolean,
    private val onToggle: (Boolean) -> Unit
) : View(context) {
    var checked: Boolean = initial
        private set
    private var progress = if (initial) 1f else 0f
    private var anim: ValueAnimator? = null
    private val trackPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val rimPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = context.dpF(1f)
    }
    private val thumbPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE }
    private val rect = RectF()

    init {
        isClickable = true
        isFocusable = true
        setOnClickListener {
            performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)
            setChecked(!checked, animate = true, notify = true)
        }
    }

    fun setChecked(value: Boolean, animate: Boolean = true, notify: Boolean = false) {
        if (checked == value && anim == null) {
            if (notify) onToggle(value)
            return
        }
        checked = value
        anim?.cancel()
        if (animate && isAttachedToWindow) {
            anim = ValueAnimator.ofFloat(progress, if (value) 1f else 0f).apply {
                duration = 260
                interpolator = SPRING
                addUpdateListener {
                    progress = it.animatedValue as Float
                    invalidate()
                }
                start()
            }
        } else {
            progress = if (value) 1f else 0f
            invalidate()
        }
        if (notify) onToggle(value)
    }

    override fun onMeasure(ws: Int, hs: Int) {
        setMeasuredDimension(context.dp(48), context.dp(28))
    }

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        val r = h * 0.5f
        val inset = context.dpF(0.6f)
        rect.set(inset, inset, w - inset, h - inset)

        val offTrack = if (palette.isDark) 0x33FFFFFF else 0x220F172A
        trackPaint.color = blendColor(offTrack, palette.accent, progress.coerceIn(0f, 1f))
        canvas.drawRoundRect(rect, r, r, trackPaint)

        rimPaint.color = if (checked) withAlpha(Color.WHITE, 0x44) else palette.border
        canvas.drawRoundRect(rect, r, r, rimPaint)

        val pad = context.dpF(3f)
        val thumbR = r - pad
        val cx = pad + thumbR + progress * (w - (pad + thumbR) * 2f)
        canvas.drawCircle(cx, h * 0.5f, thumbR, thumbPaint)
        if (!palette.isDark) {
            rimPaint.color = 0x1F151828
            canvas.drawCircle(cx, h * 0.5f, thumbR, rimPaint)
        }
    }

    private fun blendColor(a: Int, b: Int, f: Float): Int {
        val inv = 1f - f
        val aa = ((a ushr 24) * inv + (b ushr 24) * f).toInt()
        val rr = (((a ushr 16) and 0xFF) * inv + ((b ushr 16) and 0xFF) * f).toInt()
        val gg = (((a ushr 8) and 0xFF) * inv + ((b ushr 8) and 0xFF) * f).toInt()
        val bb = ((a and 0xFF) * inv + (b and 0xFF) * f).toInt()
        return (aa shl 24) or (rr shl 16) or (gg shl 8) or bb
    }

    override fun onDetachedFromWindow() {
        anim?.cancel()
        super.onDetachedFromWindow()
    }
}

fun Context.makeToggleRow(
    p: VlkPalette,
    title: String,
    subtitle: String? = null,
    checked: Boolean,
    onChanged: (Boolean) -> Unit
): Pair<LinearLayout, GlassSwitch> {
    val row = makeRow().apply {
        setPadding(0, dp(6), 0, dp(6))
    }
    val textCol = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        addView(makeText(title, p.textPrimary, 13.5f, bold = true))
        if (!subtitle.isNullOrEmpty()) {
            addView(makeText(subtitle, p.textMuted, 11.2f))
        }
    }
    row.addView(textCol, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f).apply {
        marginEnd = dp(10)
    })
    val sw = GlassSwitch(this, p, checked, onChanged)
    row.addView(sw)
    row.isClickable = true
    row.setOnClickListener { sw.performClick() }
    return row to sw
}

fun Context.makeSliderRow(
    p: VlkPalette,
    label: String,
    max: Int,
    progress: Int,
    valueFormatter: (Int) -> String,
    onChanged: (Int) -> Unit
): Triple<LinearLayout, SeekBar, TextView> {
    val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    val hdr = makeRow()
    hdr.addView(
        makeText(label, p.textSecondary, 12.2f, bold = true),
        LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
    )
    val valTv = makeText(valueFormatter(progress), p.accent, 12f, bold = true, mono = true)
    hdr.addView(valTv)
    col.addView(hdr)
    val seek = SeekBar(this).apply {
        this.max = max
        this.progress = progress.coerceIn(0, max)
        progressTintList = android.content.res.ColorStateList.valueOf(p.accent)
        thumbTintList = android.content.res.ColorStateList.valueOf(if (p.isDark) Color.WHITE else p.accent)
        progressBackgroundTintList = android.content.res.ColorStateList.valueOf(
            if (p.isDark) 0x2EFFFFFF else 0x1F151828
        )
        setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
            override fun onProgressChanged(sb: SeekBar?, prog: Int, fromUser: Boolean) {
                valTv.text = valueFormatter(prog)
                if (fromUser) onChanged(prog)
            }
            override fun onStartTrackingTouch(sb: SeekBar?) {}
            override fun onStopTrackingTouch(sb: SeekBar?) {}
        })
    }
    col.addView(seek, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(32)))
    return Triple(col, seek, valTv)
}

fun LinearLayout.addDivider(p: VlkPalette, marginVDp: Int = 4) {
    val line = View(context).apply {
        setBackgroundColor(if (p.isDark) 0x1AFFFFFF else 0x140F172A)
    }
    addView(line, LinearLayout.LayoutParams(-1, 1).apply {
        topMargin = context.dp(marginVDp)
        bottomMargin = context.dp(marginVDp)
    })
}

fun LinearLayout.addGap(dpHeight: Int) {
    addView(View(context), LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, context.dp(dpHeight)))
}

fun LinearLayout.addHGap(dpWidth: Int) {
    addView(View(context), LinearLayout.LayoutParams(context.dp(dpWidth), 1))
}

/** Smooth animated meter bar with peak-hold indicator and gradient fill (zero allocs in onDraw). */
class MeterBarView(context: Context, private val palette: VlkPalette) : View(context) {
    private val bgPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = if (palette.isDark) 0x2AFFFFFF else 0x1E0F172A
    }
    private val fgPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val peakPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE }
    private val rect = RectF()
    private var lastW = 0
    private var peakHold = 0f
    private var shown = 0f
    private var running = false

    @Volatile var level: Float = 0f
        set(value) {
            field = value.coerceIn(0f, 1f)
            if (field > peakHold) peakHold = field
            if (!running && isAttachedToWindow && visibility == View.VISIBLE) {
                running = true
                postOnAnimation(tick)
            }
        }

    private val tick = object : Runnable {
        override fun run() {
            if (!isAttachedToWindow || visibility != View.VISIBLE) {
                running = false
                return
            }
            val tgt = level
            shown += (tgt - shown) * if (tgt > shown) 0.55f else 0.14f
            if (peakHold > shown) peakHold = (peakHold - 0.008f).coerceAtLeast(shown)
            invalidate()
            if (abs(tgt - shown) > 0.004f || abs(peakHold - shown) > 0.008f) {
                postOnAnimation(this)
            } else {
                running = false
            }
        }
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        if (w > 0 && w != lastW) {
            lastW = w
            fgPaint.shader = LinearGradient(
                0f, 0f, w.toFloat(), 0f,
                intArrayOf(palette.accent, palette.emerald, palette.amber, palette.rose),
                floatArrayOf(0f, 0.55f, 0.82f, 1f),
                Shader.TileMode.CLAMP
            )
        }
    }

    override fun onDraw(canvas: Canvas) {
        val h = height.toFloat()
        val w = width.toFloat()
        if (w <= 0f || h <= 0f) return
        val r = h * 0.5f
        rect.set(0f, 0f, w, h)
        canvas.drawRoundRect(rect, r, r, bgPaint)
        if (shown > 0.008f) {
            rect.set(0f, 0f, w * shown, h)
            canvas.drawRoundRect(rect, r, r, fgPaint)
        }
        if (peakHold > 0.05f) {
            val px = (w * peakHold).coerceIn(context.dpF(2f), w - context.dpF(2f))
            rect.set(px - context.dpF(1f), 0f, px + context.dpF(1f), h)
            canvas.drawRoundRect(rect, context.dpF(1f), context.dpF(1f), peakPaint)
        }
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(tick)
        running = false
        super.onDetachedFromWindow()
    }
}
