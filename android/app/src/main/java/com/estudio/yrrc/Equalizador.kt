// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.hypot
import kotlin.math.log10
import kotlin.math.pow
import kotlin.math.roundToInt

/** Lugar de uma frequência no gráfico, de 0 a 1. */
private fun lugar(f: Float) = log10(f / 20f) / 3f
private fun frequencia(p: Float) = 20f * 1000f.pow(p)

private fun area(w: Float, h: Float, d: Density) = with(d) { Rect(44.dp.toPx(), 8.dp.toPx(), w - 8.dp.toPx(), h - 42.dp.toPx()) }

/** O equalizador: cinco pontos para arrastar sobre o som da faixa, com frequência embaixo e ganho do lado. */
@Composable
fun Equalizador(e: EdicaoAudio, x: EfeitoSom) {
    var ponto by rememberSaveable { mutableIntStateOf(4) }
    val agora by rememberUpdatedState(x)
    val letras = rememberTextMeasurer()
    val curva = remember(x.valores.toString()) { runCatching { Motor.mesaCurva(x.valores.toString(), 160) }.getOrDefault(FloatArray(160)) }
    var espectro by remember { mutableStateOf(FloatArray(0)) }
    // enquanto toca, o fundo acompanha o som
    LaunchedEffect(x.id, e.pos / (TAXA / 5)) { espectro = e.espectro(90) }
    val cor = e.faixaEscolhida?.cor?.onda ?: Color.White

    Canvas(
        Modifier.fillMaxWidth().height(290.dp).semantics { contentDescription = "Curva do equalizador, de 20 Hz a 20 kHz" }.pointerInput(x.id) {
            awaitEachGesture {
                val c = awaitFirstDown()
                val r = area(size.width.toFloat(), size.height.toFloat(), this)
                fun onde(i: Int) = Offset(r.left + r.width * lugar(agora.valor("f$i")), r.center.y - r.height / 24 * agora.valor("g$i"))
                val i = (1..5).minBy { (onde(it) - c.position).getDistance() }
                if (hypot(onde(i).x - c.position.x, onde(i).y - c.position.y) > 36.dp.toPx()) return@awaitEachGesture
                c.consume()
                ponto = i
                val sobra = onde(i) - c.position
                drag(c.id) { m ->
                    m.consume()
                    val p = m.position + sobra
                    val f = frequencia(((p.x - r.left) / r.width).coerceIn(0f, 1f)).roundToInt().toFloat()
                    val g = (((r.center.y - p.y) / r.height * 24).coerceIn(-12f, 12f) * 2).roundToInt() / 2f
                    e.valores("f$i" to f, "g$i" to g)
                }
                e.soltar()
            }
        },
    ) {
        val r = area(size.width, size.height, this)
        val fino = 1.dp.toPx()
        if (espectro.isNotEmpty()) {
            val p = Path()
            p.moveTo(r.left, r.bottom)
            espectro.forEachIndexed { i, v -> p.lineTo(r.left + r.width * (i + 0.5f) / espectro.size, r.bottom - r.height * v * 0.95f) }
            p.lineTo(r.right, r.bottom)
            p.close()
            drawPath(p, cor.copy(alpha = 0.2f))
        }
        val estilo = TextStyle(Cinza, 11.sp)
        for (g in listOf(12, 6, 0, -6, -12)) {
            val y = r.center.y - r.height / 24 * g
            drawLine(Color(if (g == 0) 0xFF8A8A8A else 0xFF3F3F3F), Offset(r.left, y), Offset(r.right, y), fino, pathEffect = if (g == 0) PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 4.dp.toPx())) else null)
            val t = letras.measure(if (g > 0) "+$g" else if (g < 0) "−${-g}" else "0", estilo)
            drawText(t, topLeft = Offset(r.left - t.size.width - 6.dp.toPx(), y - t.size.height / 2))
        }
        for ((f, nome) in listOf(20f to "20", 100f to "100", 1000f to "1 k", 10_000f to "10 k", 20_000f to "")) {
            val px = r.left + r.width * lugar(f)
            drawLine(Color(0xFF3F3F3F), Offset(px, r.top), Offset(px, r.bottom), fino)
            val t = letras.measure(nome, estilo)
            drawText(t, topLeft = Offset(px - t.size.width / 2, r.bottom + 5.dp.toPx()))
        }
        letras.measure("Frequência (Hz)", estilo).let { drawText(it, topLeft = Offset(r.center.x - it.size.width / 2, r.bottom + 22.dp.toPx())) }
        letras.measure("Ganho (dB)", estilo).let { t -> rotate(-90f, Offset(8.dp.toPx(), r.center.y)) { drawText(t, topLeft = Offset(8.dp.toPx() - t.size.width / 2, r.center.y - t.size.height / 2)) } }
        clipRect(r.left, r.top, r.right, r.bottom) {
            val p = Path()
            curva.forEachIndexed { i, g -> val o = Offset(r.left + r.width * i / (curva.size - 1), r.center.y - r.height / 24 * g); if (i == 0) p.moveTo(o.x, o.y) else p.lineTo(o.x, o.y) }
            drawPath(p, Color.White, style = Stroke(2.5.dp.toPx(), join = StrokeJoin.Round))
        }
        for (i in 1..5) {
            val o = Offset(r.left + r.width * lugar(x.valor("f$i")), r.center.y - r.height / 24 * x.valor("g$i"))
            drawCircle(Color.Black, 9.dp.toPx(), o)
            drawCircle(if (i == ponto) Amarelo else Color.White, 7.dp.toPx(), o)
        }
    }
    FichasCentro(CatalogoSom.curvas.map { it.first }, x.curva ?: -1) { e.curvaPronta(it) }
    val c = { k: String -> x.tipo.controles.first { it.chave == k } }
    val hz = "%,.0f".format(java.util.Locale.ROOT, x.valor("f$ponto")).replace(',', ' ')
    c("g$ponto").let { g -> AjusteSom("Ganho em $hz Hz", x.valor(g.chave), g.min, g.max, 0f, g.passo, g::texto, { e.valores(g.chave to it) }, e::soltar) }
    c("f$ponto").let { f -> AjusteSom("Frequência", lugar(x.valor(f.chave)) * 200, 0f, 200f, lugar(f.padrao) * 200, 1f, { "$hz Hz" }, { e.valores(f.chave to frequencia(it / 200).roundToInt().toFloat()) }, e::soltar) }
    c("l$ponto").let { l -> AjusteSom("Largura", x.valor(l.chave), l.min, l.max, l.padrao, l.passo, l::texto, { e.valores(l.chave to it) }, e::soltar) }
    c("corte").let { k -> AjusteSom(k.nome, x.valor(k.chave), k.min, k.max, k.padrao, k.passo, { if (it <= k.min) "Desligado" else k.texto(it) }, { e.valores(k.chave to it) }, e::soltar) }
    c("teto").let { k -> AjusteSom(k.nome, x.valor(k.chave), k.min, k.max, k.padrao, k.passo, { if (it >= k.max) "Desligado" else k.texto(it) }, { e.valores(k.chave to it) }, e::soltar) }
}
