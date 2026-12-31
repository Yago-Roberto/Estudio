// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package com.estudio.yrrc

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.net.Uri
import android.text.Layout
import android.text.StaticLayout
import android.text.TextPaint
import androidx.media3.common.C
import androidx.media3.common.Effect
import androidx.media3.common.MediaItem
import androidx.media3.common.OverlaySettings
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.common.audio.BaseAudioProcessor
import androidx.media3.common.audio.SpeedProvider
import androidx.media3.effect.BitmapOverlay
import androidx.media3.effect.OverlayEffect
import androidx.media3.effect.Presentation
import androidx.media3.effect.RgbMatrix
import androidx.media3.effect.ScaleAndRotateTransformation
import androidx.media3.effect.SingleColorLut
import androidx.media3.effect.StaticOverlaySettings
import androidx.media3.transformer.Composition
import androidx.media3.transformer.EditedMediaItem
import androidx.media3.transformer.EditedMediaItemSequence
import androidx.media3.transformer.Effects
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.ceil
import kotlin.math.roundToInt

/**
 * O filme no formato do Media3, igual para tocar e para exportar. [foto] dá o arquivo da foto já editada.
 * O que depende da hora do filme (passagens e textos) fica nos efeitos do conjunto, que contam o tempo desde o começo dele.
 */
fun montar(f: Filme, menor: Int, foto: (Clipe) -> Uri): Composition {
    val (w, h) = f.tamanho(menor)
    val fila = f.clipes.map { c ->
        val video = buildList<Effect> {
            // o giro do Media3 é no sentido contrário ao do relógio
            if (c.giro != 0) add(ScaleAndRotateTransformation.Builder().setRotationDegrees(-90f * c.giro).build())
            if (!c.foto) lut(c.cor)?.let(::add)
            add(Presentation.createForWidthAndHeight(w, h, if (c.preencher) Presentation.LAYOUT_SCALE_TO_FIT_WITH_CROP else Presentation.LAYOUT_SCALE_TO_FIT))
        }
        val m = MediaItem.Builder()
        if (c.foto) m.setUri(foto(c)).setMimeType("image/jpeg").setImageDurationMs((c.fim - c.inicio) / 1000)
        else m.setUri(c.origem).setClippingConfiguration(trecho(c.entrada, c.saida, c.total))
        EditedMediaItem.Builder(m.build()).setFrameRate(f.quadros).setDurationUs(if (c.foto) (c.fim - c.inicio) / 1000 * 1000 else c.total)
            .setRemoveAudio(c.foto || !c.temSom || c.mudo || c.volume <= 0f)
            .setEffects(Effects(ganho(c.volume, 0, 0, c.fim - c.inicio), video))
            .apply { if (c.velocidade != 1.0) setSpeed(Velocidade(c.velocidade.toFloat())) }
            .build()
    }
    val faixas = mutableListOf(EditedMediaItemSequence.Builder(setOf(C.TRACK_TYPE_VIDEO, C.TRACK_TYPE_AUDIO)).addItems(fila).build())
    for (linha in linhas(f.sons.filter { it.volume > 0f && it.inicio < f.duracao })) {
        val b = EditedMediaItemSequence.Builder(setOf(C.TRACK_TYPE_AUDIO))
        var t = 0L
        for (s in linha.sortedBy { it.inicio }.map { it as Som }) {
            // o som acaba junto com o filme
            val fim = minOf(s.fim, f.duracao)
            val saida = if (fim == s.fim) s.saida else s.entrada + ((fim - s.inicio) * s.velocidade).toLong()
            if (saida - s.entrada < 1000) continue
            if (s.inicio > t) b.addGap(s.inicio - t)
            b.addItem(
                EditedMediaItem.Builder(MediaItem.Builder().setUri(s.origem).setClippingConfiguration(trecho(s.entrada, saida, s.total)).build())
                    .setRemoveVideo(true).setDurationUs(s.total).setEffects(Effects(ganho(s.volume, s.sobe, s.desce, s.fim - s.inicio), emptyList()))
                    .apply { if (s.velocidade != 1.0) setSpeed(Velocidade(s.velocidade.toFloat())) }.build(),
            )
            t = fim
        }
        if (t > 0) faixas += b.build()
    }
    val conjunto = buildList<Effect> {
        if (f.escurece.any { it.first > 0 || it.second > 0 }) add(Escurece(f))
        val textos = f.textos.filter { it.texto.isNotBlank() }
        if (textos.isNotEmpty()) add(OverlayEffect(textos.map { Letreiro(it, w, h, SEGUNDO / f.quadros) }))
    }
    return Composition.Builder(faixas).setEffects(Effects(emptyList(), conjunto))
        // vídeo HDR do celular vira SDR, que é onde os controles de cor funcionam
        .setHdrMode(Composition.HDR_MODE_TONE_MAP_HDR_TO_SDR_USING_OPEN_GL).build()
}

private fun trecho(entrada: Long, saida: Long, total: Long) = MediaItem.ClippingConfiguration.Builder().setStartPositionUs(entrada)
    .apply { if (saida < total) setEndPositionUs(saida) }.build()

private class Velocidade(private val v: Float) : SpeedProvider {
    override fun getSpeed(timeUs: Long) = v
    override fun getNextSpeedChangeTimeUs(timeUs: Long) = C.TIME_UNSET
}

/** A mesma conta de cor do Windows, em tabela. Nulo se a cor fica como veio. */
fun cubo(cor: String, n: Int = 33): Array<Array<IntArray>>? {
    val b = Motor.lut(cor, n)
    if (b.isEmpty()) return null
    // o motor varia o vermelho primeiro; o Media3 pede [vermelho][verde][azul]
    return Array(n) { r -> Array(n) { g -> IntArray(n) { a ->
        val i = (r + n * (g + n * a)) * 3
        (0xFF shl 24) or ((b[i].toInt() and 255) shl 16) or ((b[i + 1].toInt() and 255) shl 8) or (b[i + 2].toInt() and 255)
    } } }
}

/** Passa a tabela numa imagem ARGB, misturando os oito pontos vizinhos. */
fun colorir(p: IntArray, t: Array<Array<IntArray>>): IntArray {
    val n = t.size - 1
    return IntArray(p.size) { k ->
        val c = p[k]
        val r = (c shr 16 and 255) * n
        val g = (c shr 8 and 255) * n
        val b = (c and 255) * n
        val (r0, g0, b0) = intArrayOf(r / 255, g / 255, b / 255)
        val (r1, g1, b1) = intArrayOf(minOf(r0 + 1, n), minOf(g0 + 1, n), minOf(b0 + 1, n))
        val (fr, fg, fb) = floatArrayOf(r % 255 / 255f, g % 255 / 255f, b % 255 / 255f)
        fun canal(s: Int): Int {
            fun em(i: Int, j: Int) = (t[i][j][b0] shr s and 255) * (1 - fb) + (t[i][j][b1] shr s and 255) * fb
            return ((em(r0, g0) * (1 - fg) + em(r0, g1) * fg) * (1 - fr) + (em(r1, g0) * (1 - fg) + em(r1, g1) * fg) * fr).roundToInt()
        }
        (0xFF shl 24) or (canal(16) shl 16) or (canal(8) shl 8) or canal(0)
    }
}

private fun lut(cor: String): Effect? = cubo(cor)?.let(SingleColorLut::createFromCube)

/** As passagens: a imagem escurece até o preto e volta. */
class Escurece(f: Filme) : RgbMatrix {
    private val clipes = f.clipes.zip(f.escurece) { c, e -> longArrayOf(c.inicio, c.fim, e.first, e.second) }

    fun luz(t: Long): Float {
        val (a, b, sobe, desce) = clipes.find { t < it[1] } ?: return 1f
        val k = if (sobe > 0) (t - a).toFloat() / sobe else 1f
        val d = if (desce > 0) (b - t).toFloat() / desce else 1f
        return minOf(k, d).coerceIn(0f, 1f)
    }

    override fun getMatrix(presentationTimeUs: Long, useHdr: Boolean): FloatArray {
        val l = luz(presentationTimeUs)
        return floatArrayOf(l, 0f, 0f, 0f, 0f, l, 0f, 0f, 0f, 0f, l, 0f, 0f, 0f, 0f, 1f)
    }
}

/** Um texto por cima da imagem, só no tempo dele. */
private class Letreiro(private val t: Texto, w: Int, h: Int, quadro: Long) : BitmapOverlay() {
    private val imagem by lazy { desenharTexto(t, w, h) }
    private val lugar = StaticOverlaySettings.Builder().setBackgroundFrameAnchor(t.x * 2 - 1, 1 - t.y * 2)
    // o texto já vale no quadro em que a agulha estava quando ele nasceu
    private val hora = t.inicio - quadro + 1..t.fim - quadro
    private val aceso = lugar.setAlphaScale(1f).build()
    private val apagado = lugar.setAlphaScale(0f).build()
    override fun getBitmap(presentationTimeUs: Long): Bitmap = imagem
    override fun getOverlaySettings(presentationTimeUs: Long): OverlaySettings = if (presentationTimeUs in hora) aceso else apagado
}

fun desenharTexto(t: Texto, w: Int, h: Int): Bitmap {
    val tam = t.tamanho / 100f * minOf(w, h)
    val tinta = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
        textSize = tam
        color = t.cor
        typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        if (!t.fundo) setShadowLayer(tam * 0.12f, tam * 0.02f, tam * 0.02f, 0xC0000000.toInt())
    }
    val largura = t.texto.lines().maxOf { ceil(Layout.getDesiredWidth(it, tinta)).toInt() }.coerceIn(1, (w * 0.96f).toInt())
    val l = StaticLayout.Builder.obtain(t.texto, 0, t.texto.length, tinta, largura).setAlignment(Layout.Alignment.ALIGN_CENTER).setIncludePad(false).build()
    val folga = (tam * 0.3f).roundToInt()
    val b = Bitmap.createBitmap(largura + folga * 2, l.height + folga * 2, Bitmap.Config.ARGB_8888)
    Canvas(b).apply {
        if (t.fundo) drawRoundRect(0f, 0f, b.width.toFloat(), b.height.toFloat(), folga.toFloat(), folga.toFloat(), Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0x99000000.toInt() })
        translate(folga.toFloat(), folga.toFloat())
        l.draw(this)
    }
    return b
}

private fun ganho(volume: Float, sobe: Long, desce: Long, duracao: Long): List<AudioProcessor> =
    if (volume == 100f && sobe == 0L && desce == 0L) emptyList() else listOf(Ganho(volume / 100f, sobe, desce, duracao))

/** Volume com subida e descida. Acima de 100% o som satura em vez de dar a volta e estalar. */
class Ganho(private val volume: Float, private val sobe: Long, private val desce: Long, private val duracao: Long) : BaseAudioProcessor() {
    private var quadro = 0L

    override fun onConfigure(inputAudioFormat: AudioProcessor.AudioFormat): AudioProcessor.AudioFormat {
        if (inputAudioFormat.encoding != C.ENCODING_PCM_16BIT) throw AudioProcessor.UnhandledAudioFormatException(inputAudioFormat)
        return inputAudioFormat
    }

    override fun onFlush(streamMetadata: AudioProcessor.StreamMetadata) {
        quadro = streamMetadata.positionOffsetUs * inputAudioFormat.sampleRate / SEGUNDO
    }

    fun fator(t: Long): Float {
        val s = if (sobe > 0) t.toFloat() / sobe else 1f
        val d = if (desce > 0) (duracao - t).toFloat() / desce else 1f
        return volume * minOf(s, d).coerceIn(0f, 1f)
    }

    override fun queueInput(inputBuffer: ByteBuffer) {
        val fora = replaceOutputBuffer(inputBuffer.remaining()).order(ByteOrder.nativeOrder())
        while (inputBuffer.remaining() >= inputAudioFormat.bytesPerFrame) {
            val k = fator(quadro * SEGUNDO / inputAudioFormat.sampleRate)
            repeat(inputAudioFormat.channelCount) { fora.putShort((inputBuffer.getShort() * k).roundToInt().coerceIn(-32768, 32767).toShort()) }
            quadro++
        }
        fora.flip()
    }
}
