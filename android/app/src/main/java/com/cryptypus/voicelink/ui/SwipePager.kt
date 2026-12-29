package com.cryptypus.voicelink.ui

import android.content.Context
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.inputmethod.InputMethodManager
import android.widget.HorizontalScrollView
import android.widget.SeekBar
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.exp
import kotlin.math.roundToInt

/** Tag for views that own horizontal gestures (sliders, PTT pads, custom controls). */
const val NO_SWIPE = "no-swipe"

/**
 * Persistent horizontal pager moved solely by translationX — zero re-measurement or re-inflation on swipe.
 * Finger drag scrubs position 1:1 with the linked SlidingPill; release settles with a critically damped spring
 * seeded with the exact finger velocity.
 */
class SwipePager(
    c: Context,
    private val onPosition: (Float) -> Unit,
    private val onMotion: () -> Unit = {},
    private val onSettled: (Int) -> Unit = {}
) : ViewGroup(c) {
    var position = 0f
        private set
    var page = 0
        private set
    var swipeEnabled = true

    private val slop = ViewConfiguration.get(c).scaledTouchSlop
    private var tracker: VelocityTracker? = null
    private var downX = 0f
    private var downY = 0f
    private var startPos = 0f
    private var dragging = false
    private var blocked = false

    private var target = 0
    private var x0 = 0f
    private var v0 = 0f
    private var startNs = 0L

    private val step = object : Runnable {
        override fun run() {
            val t = (System.nanoTime() - startNs) / 1_000_000_000f
            val w = 21f
            val k = v0 + w * x0
            val offset = (x0 + k * t) * exp(-w * t)
            if (abs(offset) < 0.0012f && t > 0.10f) {
                finish()
            } else {
                move(target + offset)
                postOnAnimation(this)
            }
        }
    }

    fun setPageImmediate(i: Int) {
        if (childCount == 0) return
        val clamped = i.coerceIn(0, childCount - 1)
        removeCallbacks(step)
        page = clamped
        target = clamped
        move(clamped.toFloat())
        layers(false)
    }

    fun animateTo(i: Int, velocity: Float = 0f) {
        if (childCount == 0) return
        val clamped = i.coerceIn(0, childCount - 1)
        removeCallbacks(step)
        hideKeyboard()
        target = clamped
        x0 = position - clamped
        v0 = velocity.coerceIn(-8f, 8f)
        startNs = System.nanoTime()
        layers(true)
        onMotion()
        postOnAnimation(step)
    }

    private fun finish() {
        removeCallbacks(step)
        page = target
        move(target.toFloat())
        layers(false)
        onSettled(page)
    }

    private fun move(p: Float) {
        position = p
        val w = width
        for (i in 0 until childCount) {
            val child = getChildAt(i)
            val offset = i - p
            child.translationX = offset * w
            val show = abs(offset) < 1.001f
            val wanted = if (show) View.VISIBLE else View.INVISIBLE
            if (child.visibility != wanted) child.visibility = wanted
        }
        onPosition(p)
    }

    private fun layers(on: Boolean) {
        val type = if (on) View.LAYER_TYPE_HARDWARE else View.LAYER_TYPE_NONE
        for (i in 0 until childCount) {
            val ch = getChildAt(i)
            if (ch.layerType != type) ch.setLayerType(type, null)
        }
    }

    private fun hideKeyboard() {
        val focused = findFocus() ?: return
        focused.clearFocus()
        (context.getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager)
            ?.hideSoftInputFromWindow(windowToken, 0)
    }

    private fun ownsHorizontal(v: View, x: Float, y: Float): Boolean {
        if (v.visibility != View.VISIBLE || x < 0 || y < 0 || x > v.width || y > v.height) return false
        if (v is SeekBar || v.tag == NO_SWIPE) return true
        if (v is HorizontalScrollView && (v.canScrollHorizontally(1) || v.canScrollHorizontally(-1))) return true
        if (v is ViewGroup) {
            for (i in 0 until v.childCount) {
                val ch = v.getChildAt(i)
                val cx = x + v.scrollX - ch.left - ch.translationX
                val cy = y + v.scrollY - ch.top - ch.translationY
                if (ownsHorizontal(ch, cx, cy)) return true
            }
        }
        return false
    }

    override fun onInterceptTouchEvent(e: MotionEvent): Boolean {
        if (!swipeEnabled || childCount <= 1) return false
        track(e)
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                begin(e)
                if (abs(position - target) > 0.01f) {
                    removeCallbacks(step)
                    dragging = true
                    layers(true)
                }
                blocked = page in 0 until childCount && ownsHorizontal(getChildAt(page), e.x, e.y)
            }
            MotionEvent.ACTION_POINTER_DOWN -> if (!dragging) blocked = true
            MotionEvent.ACTION_MOVE -> maybeStart(e)
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> if (dragging) release(e)
        }
        return dragging
    }

    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (!swipeEnabled || childCount <= 1) return false
        if (e.actionMasked != MotionEvent.ACTION_DOWN) track(e)
        when (e.actionMasked) {
            MotionEvent.ACTION_MOVE -> {
                maybeStart(e)
                if (dragging && width > 0) {
                    var p = startPos - (e.x - downX) / width
                    val last = (childCount - 1).toFloat()
                    if (p < 0f) p *= 0.28f
                    if (p > last) p = last + (p - last) * 0.28f
                    move(p)
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> if (dragging) release(e)
        }
        return true
    }

    private fun begin(e: MotionEvent) {
        downX = e.x
        downY = e.y
        startPos = position
        dragging = false
    }

    private fun maybeStart(e: MotionEvent) {
        if (dragging || blocked) return
        val dx = e.x - downX
        val dy = e.y - downY
        if (abs(dx) > slop && abs(dx) > abs(dy) * 1.32f) {
            dragging = true
            downX = e.x
            startPos = position
            removeCallbacks(step)
            hideKeyboard()
            layers(true)
            onMotion()
            parent?.requestDisallowInterceptTouchEvent(true)
        }
    }

    private fun track(e: MotionEvent) {
        if (e.actionMasked == MotionEvent.ACTION_DOWN) {
            tracker?.recycle()
            tracker = VelocityTracker.obtain()
        }
        tracker?.addMovement(e)
    }

    private fun release(e: MotionEvent) {
        dragging = false
        tracker?.computeCurrentVelocity(1000)
        val velPages = if (e.actionMasked == MotionEvent.ACTION_CANCEL || width == 0) 0f
        else -(tracker?.xVelocity ?: 0f) / width
        tracker?.recycle()
        tracker = null
        val from = startPos.roundToInt()
        val next = when {
            velPages > 0.72f -> position.toInt() + 1
            velPages < -0.72f -> ceil(position).toInt() - 1
            else -> position.roundToInt()
        }.coerceIn((from - 1).coerceAtLeast(0), (from + 1).coerceAtMost(childCount - 1))
        animateTo(next, velPages)
    }

    override fun onMeasure(ws: Int, hs: Int) {
        val w = MeasureSpec.getSize(ws)
        val h = MeasureSpec.getSize(hs)
        setMeasuredDimension(w, h)
        val cw = MeasureSpec.makeMeasureSpec(w, MeasureSpec.EXACTLY)
        val ch = MeasureSpec.makeMeasureSpec(h, MeasureSpec.EXACTLY)
        for (i in 0 until childCount) getChildAt(i).measure(cw, ch)
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        val w = r - l
        val h = b - t
        for (i in 0 until childCount) getChildAt(i).layout(0, 0, w, h)
        move(position)
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(step)
        tracker?.recycle()
        tracker = null
        super.onDetachedFromWindow()
    }
}
