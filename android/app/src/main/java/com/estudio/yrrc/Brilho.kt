// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import android.graphics.Bitmap
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.toArgb
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/** O roxo azulado de quando a foto não tem cor, como nas telas da One UI. */
private val SemCor = Color(0xFF4A3FC4)

/** A cor que mais chama atenção na imagem: as vivas pesam mais que as cinzas. */
private fun corDe(img: ImageBitmap): Color {
    val b = img.asAndroidBitmap()
    val p = IntArray(24 * 24)
    Bitmap.createScaledBitmap(b, 24, 24, true).getPixels(p, 0, 24, 0, 0, 24, 24)
    var r = 0f; var g = 0f; var a = 0f; var peso = 0f
    for (x in p) {
        val (vr, vg, vb) = Triple((x shr 16 and 255) / 255f, (x shr 8 and 255) / 255f, (x and 255) / 255f)
        val croma = maxOf(vr, vg, vb) - minOf(vr, vg, vb)
        val w = 0.05f + croma * croma * 4f
        r += vr * w; g += vg * w; a += vb * w; peso += w
    }
    val c = Color(r / peso, g / peso, a / peso)
    val croma = maxOf(c.red, c.green, c.blue) - minOf(c.red, c.green, c.blue)
    // a média de uma foto sai apagada: a cor vai viva para o fundo, e só o tom é o dela
    val hsv = FloatArray(3).also { android.graphics.Color.colorToHSV(c.toArgb(), it) }
    val viva = Color.hsv(hsv[0], hsv[1].coerceIn(0.62f, 0.9f), hsv[2].coerceAtLeast(0.72f))
    return lerp(SemCor, viva, (croma / 0.12f).coerceIn(0f, 1f))
}

/** Um tom ao lado no círculo de cores, para o brilho não ficar chapado. */
private fun Color.vizinha(): Color {
    val hsv = FloatArray(3)
    android.graphics.Color.colorToHSV(toArgb(), hsv)
    return Color.hsv((hsv[0] + 38f) % 360f, hsv[1] * 0.8f, hsv[2])
}

/** O fundo dos editores: duas manchas de luz com a cor da imagem, que se mexem devagar no pé da tela, como no player do Música. Sem [img], fica a última cor; com [cores], valem elas. */
@Composable
fun Brilho(img: ImageBitmap?, cores: Pair<Color, Color>? = null) {
    val alvo by produceState(SemCor, img) { if (img != null) withContext(Dispatchers.Default) { runCatching { corDe(img) } }.getOrNull()?.let { value = it } }
    val cor by animateColorAsState(alvo, tween(600), label = "brilho")
    val uma by animateColorAsState(cores?.first ?: cor, tween(600), label = "brilho")
    val outra by animateColorAsState(cores?.second ?: cor.vizinha(), tween(600), label = "brilho")
    val t = remember { mutableFloatStateOf(0f) }
    LaunchedEffect(Unit) {
        // parado quando a pessoa desliga as animações do aparelho
        while ((coroutineContext[MotionDurationScale]?.scaleFactor ?: 1f) > 0f) {
            delay(66)
            t.floatValue = (System.nanoTime() / 1_000_000 % 12_000) / 12_000f
        }
    }
    Canvas(Modifier.fillMaxSize()) {
        val a = 2 * PI.toFloat() * t.floatValue
        // deitada, a luz continua só no pé da tela
        val base = minOf(size.width, size.height * 0.85f)
        fun mancha(c: Color, x: Float, y: Float, r: Float) {
            val centro = Offset(size.width * x, size.height * y)
            val raio = base * r
            drawCircle(Brush.radialGradient(0f to c.copy(alpha = 0.34f), 0.55f to c.copy(alpha = 0.153f), 1f to c.copy(alpha = 0f), center = centro, radius = raio), raio, centro)
        }
        mancha(uma, 0.72f + 0.1f * cos(a), 0.92f + 0.02f * sin(a), 0.72f + 0.05f * sin(a))
        mancha(outra, 0.26f + 0.08f * sin(a), 0.95f + 0.02f * cos(a), 0.64f + 0.05f * cos(a))
    }
}
