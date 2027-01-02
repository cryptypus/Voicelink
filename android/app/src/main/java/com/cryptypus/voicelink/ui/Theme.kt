package com.cryptypus.voicelink.ui

import android.graphics.Color

data class VlkPalette(
    val isDark: Boolean,
    val canvasBg: Int,
    val cardBg: Int,
    val surfaceBg: Int,
    val dockBg: Int,
    val sheetBg: Int,
    val inputBg: Int,
    val border: Int,
    val borderStrong: Int,
    val textPrimary: Int,
    val textSecondary: Int,
    val textMuted: Int,
    val accent: Int,
    val accentSoft: Int,
    val cyan: Int,
    val emerald: Int,
    val emeraldSoft: Int,
    val amber: Int,
    val amberSoft: Int,
    val rose: Int,
    val roseSoft: Int
)

/**
 * Eye-pleasing smoked glass palettes tuned specifically for translucency:
 * - Dark: Velvet Graphite + Soft Periwinkle Iris + subtle Lavender/Mauve ambient depth (zero muddy teal).
 * - Light: Warm Pearl Alabaster + Calm Indigo-Iris frosted glass.
 */
object VlkThemes {
    val OLED_DARK = VlkPalette(
        isDark = true,
        canvasBg = Color.parseColor("#0B0B10"),
        cardBg = Color.parseColor("#4D1E1E2B"),      // Smoked translucent glass (~30% charcoal-violet tint)
        surfaceBg = Color.parseColor("#16FFFFFF"),   // Whisper-soft frosted mist inner surface
        dockBg = Color.parseColor("#EC151520"),      // Rich floating smoked glass dock (readable over scrolling cards)
        sheetBg = Color.parseColor("#DF14141E"),     // Modal frosted sheet over real window blur
        inputBg = Color.parseColor("#3807070D"),     // Subtle recessed glass field
        border = Color.parseColor("#18FFFFFF"),      // Delicate hairline rim (no wireframe box soup)
        borderStrong = Color.parseColor("#2EFFFFFF"),
        textPrimary = Color.parseColor("#F1F2F7"),   // Soft warm white, gentle on OLED
        textSecondary = Color.parseColor("#B5BACB"),
        textMuted = Color.parseColor("#7D8296"),
        accent = Color.parseColor("#9BA5FF"),        // Calm soft periwinkle-iris
        accentSoft = Color.parseColor("#288B9CFF"),
        cyan = Color.parseColor("#9FC5FF"),          // Soft mist sky
        emerald = Color.parseColor("#5CD49A"),       // Soft sage-mint (status dot / speaking ring only)
        emeraldSoft = Color.parseColor("#225CD49A"),
        amber = Color.parseColor("#F0C27B"),         // Warm champagne amber
        amberSoft = Color.parseColor("#24F0C27B"),
        rose = Color.parseColor("#F07C8C"),          // Muted dusty coral-rose
        roseSoft = Color.parseColor("#28F07C8C")
    )

    val LIGHT = VlkPalette(
        isDark = false,
        canvasBg = Color.parseColor("#F1F2F7"),
        cardBg = Color.parseColor("#B8FFFFFF"),
        surfaceBg = Color.parseColor("#0E151828"),
        dockBg = Color.parseColor("#F4F5F6FC"),
        sheetBg = Color.parseColor("#EEF7F7FC"),
        inputBg = Color.parseColor("#0A151828"),
        border = Color.parseColor("#14151828"),
        borderStrong = Color.parseColor("#26151828"),
        textPrimary = Color.parseColor("#151722"),
        textSecondary = Color.parseColor("#42475B"),
        textMuted = Color.parseColor("#72788E"),
        accent = Color.parseColor("#5B63E0"),
        accentSoft = Color.parseColor("#1F5B63E0"),
        cyan = Color.parseColor("#4E88D6"),
        emerald = Color.parseColor("#229A6A"),
        emeraldSoft = Color.parseColor("#1E229A6A"),
        amber = Color.parseColor("#C2862E"),
        amberSoft = Color.parseColor("#1EC2862E"),
        rose = Color.parseColor("#D64F64"),
        roseSoft = Color.parseColor("#1ED64F64")
    )
}
