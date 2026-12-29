package com.cryptypus.voicelink.ui

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.view.GestureDetector
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.View
import kotlin.math.max
import kotlin.math.min

/**
 * Direct-in-memory Bitmap renderer for encrypted VoiceLink Screen Share & Camera streams.
 * Zero disk writes, zero URI cache, zero flicker, smooth pinch/double-tap zoom & pan.
 */
class VideoStageView(context: Context) : View(context) {
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG or Paint.FILTER_BITMAP_FLAG)
    private val dst = RectF()
    private val lock = Any()

    @Volatile private var currentBitmap: Bitmap? = null
    @Volatile var zoom: Float = 1f
        set(value) {
            field = value.coerceIn(1f, 5f)
            if (field <= 1.01f) {
                panX = 0f; panY = 0f
            }
            if (visibility == View.VISIBLE && isAttachedToWindow) {
                postInvalidateOnAnimation()
            }
        }
    private var panX = 0f
    private var panY = 0f
    private var zoomAnim: ValueAnimator? = null

    var fill = false
        set(value) {
            field = value; panX = 0f; panY = 0f
            if (visibility == View.VISIBLE && isAttachedToWindow) invalidate()
        }
    var onTap: (() -> Unit)? = null

    private val pinch = ScaleGestureDetector(context, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
        override fun onScale(d: ScaleGestureDetector): Boolean {
            zoomAnim?.cancel()
            val old = zoom
            val next = (old * d.scaleFactor).coerceIn(1f, 5f)
            val k = next / old
            panX = (d.focusX - width / 2f) * (1 - k) + panX * k
            panY = (d.focusY - height / 2f) * (1 - k) + panY * k
            zoom = next
            return true
        }
    })
    private val taps = GestureDetector(context, object : GestureDetector.SimpleOnGestureListener() {
        override fun onDown(e: MotionEvent) = true
        override fun onSingleTapConfirmed(e: MotionEvent): Boolean {
            onTap?.invoke(); return true
        }
        override fun onDoubleTap(e: MotionEvent): Boolean {
            zoomAnim?.cancel()
            val to = if (zoom > 1.05f) 1f else 2.5f
            if (to > 1f) {
                panX = (width / 2f - e.x) * 1.5f
                panY = (height / 2f - e.y) * 1.5f
            }
            zoomAnim = ValueAnimator.ofFloat(zoom, to).apply {
                duration = 220
                addUpdateListener { zoom = it.animatedValue as Float }
                start()
            }
            return true
        }
        override fun onScroll(a: MotionEvent?, b: MotionEvent, dx: Float, dy: Float): Boolean {
            if (zoom <= 1.01f && !fill) return false
            panX -= dx; panY -= dy
            invalidate()
            return true
        }
    })

    fun setBitmapFrame(bmp: Bitmap?) {
        synchronized(lock) {
            currentBitmap = bmp
        }
        if (visibility == View.VISIBLE && isAttachedToWindow) {
            postInvalidateOnAnimation()
        }
    }

    fun clearFrame() {
        synchronized(lock) {
            currentBitmap = null
        }
        panX = 0f; panY = 0f
        if (isAttachedToWindow) postInvalidateOnAnimation()
    }

    override fun onDetachedFromWindow() {
        zoomAnim?.cancel()
        zoomAnim = null
        super.onDetachedFromWindow()
    }

    override fun onDraw(canvas: Canvas) {
        canvas.drawColor(Color.BLACK)
        val bmp = synchronized(lock) { currentBitmap } ?: return
        if (bmp.isRecycled || bmp.width <= 0 || bmp.height <= 0 || width <= 0 || height <= 0) return

        val vw = width.toFloat()
        val vh = height.toFloat()
        val sx = vw / bmp.width
        val sy = vh / bmp.height
        val scale = (if (fill) max(sx, sy) else min(sx, sy)) * zoom
        val dw = bmp.width * scale
        val dh = bmp.height * scale

        val maxPanX = ((dw - vw) * 0.5f).coerceAtLeast(0f)
        val maxPanY = ((dh - vh) * 0.5f).coerceAtLeast(0f)
        panX = panX.coerceIn(-maxPanX, maxPanX)
        panY = panY.coerceIn(-maxPanY, maxPanY)

        val left = (vw - dw) * 0.5f + panX
        val top = (vh - dh) * 0.5f + panY
        dst.set(left, top, left + dw, top + dh)
        canvas.drawBitmap(bmp, null, dst, paint)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.pointerCount > 1 || zoom > 1.01f || fill) {
            parent?.requestDisallowInterceptTouchEvent(true)
        } else if (event.actionMasked == MotionEvent.ACTION_UP || event.actionMasked == MotionEvent.ACTION_CANCEL) {
            parent?.requestDisallowInterceptTouchEvent(false)
        }
        pinch.onTouchEvent(event)
        taps.onTouchEvent(event)
        return true
    }
}
