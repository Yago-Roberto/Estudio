// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEvent
import androidx.compose.ui.input.pointer.PointerEventTimeoutCancellationException
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import kotlin.math.roundToInt

/** A foto e os gestos: pinça amplia, segurar mostra o original, no corte arrasta a foto ou as alças, no apagador pinta. */
@Composable
fun Palco(e: Edicao, modo: Int, pincel: Float, apaga: Boolean, pro: Boolean, mod: Modifier) = BoxWithConstraints(mod.clipToBounds(), Alignment.Center) {
    val d = LocalDensity.current
    val margem = with(d) { (if (e.ferramenta == Ferramenta.Cortar) 20.dp else 8.dp).toPx() }
    val area = Size(constraints.maxWidth - margem * 2, constraints.maxHeight - margem * 2)
    var zoom by remember(e.ferramenta, area) { mutableFloatStateOf(1f) }
    var desloca by remember(e.ferramenta, area) { mutableStateOf(Offset.Zero) }
    var traco by remember(e.ferramenta) { mutableStateOf<List<Offset>>(emptyList()) }
    /** Alças sendo puxadas: o pedaço da foto que vai ficar, de 0 a 1. */
    var pedaco by remember(e.ferramenta) { mutableStateOf<Rect?>(null) }
    LaunchedEffect(area, zoom, e) { e.tamanho((area.width * zoom).roundToInt(), (area.height * zoom).roundToInt()) }
    LaunchedEffect(e.apagando, e.procurando) { if (!e.apagando && e.procurando == null) traco = emptyList() }
    val apagaAgora by rememberUpdatedState(apaga)
    // a foto nova chegou com o corte feito
    LaunchedEffect(e.imagem) { pedaco = null }

    val img = e.imagem
    if (img == null) {
        CircularProgressIndicator(color = Color.White)
        return@BoxWithConstraints
    }
    val k = minOf(area.width / img.width, area.height / img.height)
    val base = Size(img.width * k, img.height * k)
    val centro = Offset(constraints.maxWidth / 2f, constraints.maxHeight / 2f)
    val foto = Rect(centro + desloca - Offset(base.width, base.height) * (zoom / 2), base * zoom)
    val fotoAgora by rememberUpdatedState(foto)
    val baseAgora by rememberUpdatedState(base)
    val raio = with(d) { pincel.dp.toPx() } / 2
    val raioAgora by rememberUpdatedState(raio)
    val modoAgora by rememberUpdatedState(modo)

    fun ampliar(c: Offset, pan: Offset, z: Float) {
        val novo = (zoom * z).coerceIn(1f, 8f)
        // o ponto entre os dedos fica parado
        desloca = desloca + pan - (c - centro - desloca) * (novo / zoom - 1f)
        zoom = novo
        val sobra = Offset(maxOf(0f, (baseAgora.width * zoom - area.width) / 2), maxOf(0f, (baseAgora.height * zoom - area.height) / 2))
        desloca = Offset(desloca.x.coerceIn(-sobra.x, sobra.x), desloca.y.coerceIn(-sobra.y, sobra.y))
    }

    Canvas(
        Modifier.fillMaxSize().testTag("palco").semantics { contentDescription = "Foto em edição" }.pointerInput(e, e.ferramenta) {
            val alcance = 28.dp.toPx()
            awaitEachGesture {
                val dedo = awaitFirstDown()
                val f = fotoAgora
                fun naFoto(p: Offset) = Offset((p.x - f.left) / f.width, (p.y - f.top) / f.height)
                val mascara = e.estado.aberta?.tipo?.takeIf { e.ferramenta == Ferramenta.Mascaras && e.vista == Motor.SEM_MOLDURA && e.procurando == null }
                val amplia = { ev: PointerEvent -> ampliar(ev.calculateCentroid().takeIf { it != Offset.Unspecified } ?: centro, ev.calculatePan(), ev.calculateZoom()) }
                val dentro = f.contains(dedo.position)
                if (e.contaGotas) {
                    if (arrastar(amplia) { } && dentro && e.vista == Motor.SEM_MOLDURA) naFoto(dedo.position).let { e.pro("neutro", "x" to it.x, "y" to it.y); e.pedirCinza(false) }
                    return@awaitEachGesture
                }
                if (mascara == "cor") {
                    if (arrastar(amplia) { } && dentro) naFoto(dedo.position).let { e.pro("mascara_cor", "x" to it.x, "y" to it.y) }
                    return@awaitEachGesture
                }
                if (mascara == "pincel" || mascara == "objeto") {
                    val pontos = mutableListOf(naFoto(dedo.position))
                    traco = pontos.toList()
                    val um = arrastar(amplia) { pontos += naFoto(it); traco = pontos.toList() }
                    if (um && mascara == "pincel") e.pro("mascara_traco", "pontos" to e.emJson(pontos), "raio" to raioAgora / maxOf(f.width, f.height), "apaga" to apagaAgora)
                    if (um && mascara == "objeto" && pontos.size > 4) e.volta(pontos) else traco = emptyList()
                    return@awaitEachGesture
                }
                if (mascara == "linear" || mascara == "radial") {
                    val i = e.estado.pegas.indices.minByOrNull { (naTela(f, e.estado.pegas[it]) - dedo.position).getDistance() } ?: 0
                    if ((naTela(f, e.estado.pegas[i]) - dedo.position).getDistance() < 40.dp.toPx()) {
                        arrastar(amplia) { p -> naFoto(p).let { e.pro("mascara_pega", "i" to i, "x" to it.x, "y" to it.y, vivo = true) } }
                        e.soltar()
                        return@awaitEachGesture
                    }
                }
                if (e.ferramenta == Ferramenta.Moldura && e.vista == Motor.EDITADA) {
                    val q = naFoto(dedo.position)
                    val folga = 14.dp.toPx() / f.width
                    val i = e.estado.textos.indexOfLast { abs(q.x - it.x) < it.caixa.x + folga && abs(q.y - it.y) < it.caixa.y + folga * f.width / f.height }
                    if (i >= 0) {
                        e.texto = i
                        val t = e.estado.textos[i]
                        arrastar(amplia) { p -> naFoto(p).let { e.pro("texto_mudar", "i" to i, "texto" to t.json(x = t.x + it.x - q.x, y = t.y + it.y - q.y), vivo = true) } }
                        e.soltar()
                        return@awaitEachGesture
                    }
                }
                when (e.ferramenta) {
                    Ferramenta.Apagar -> {
                        val pode = !e.apagando && e.vista == Motor.INTEIRA
                        val pontos = mutableListOf(naFoto(dedo.position))
                        var dois = false
                        while (true) {
                            val ev = awaitPointerEvent()
                            if (ev.changes.count { it.pressed } > 1) { dois = true; traco = emptyList() }
                            if (dois) ampliar(ev.calculateCentroid().takeIf { it != Offset.Unspecified } ?: centro, ev.calculatePan(), ev.calculateZoom())
                            else if (pode) {
                                ev.changes.first().let { c -> if (c.positionChanged()) c.historical.forEach { pontos += naFoto(it.position) }; pontos += naFoto(c.position) }
                                traco = pontos.toList()
                            }
                            ev.changes.forEach { it.consume() }
                            if (ev.changes.none { it.pressed }) break
                        }
                        // uma volta precisa de tamanho: um toque sem querer não apaga nada
                        if (!dois && pode && (modoAgora != 1 || pontos.size > 4)) {
                            if (f.inflate(raioAgora).let { r -> pontos.any { r.contains(Offset(f.left + it.x * f.width, f.top + it.y * f.height)) } })
                                e.apagar(modoAgora, pontos, raioAgora / maxOf(f.width, f.height))
                            else traco = emptyList()
                        } else if (pode) traco = emptyList()
                    }
                    Ferramenta.Cortar -> {
                        val p = dedo.position
                        val perto = e.estado.proporcao == 0 && f.inflate(alcance).contains(p)
                        val (esq, dir) = (perto && abs(p.x - f.left) < alcance) to (perto && abs(p.x - f.right) < alcance)
                        val (topo, pe) = (perto && abs(p.y - f.top) < alcance) to (perto && abs(p.y - f.bottom) < alcance)
                        val alca = esq || dir || topo || pe
                        var mexeu = false
                        while (true) {
                            val ev = awaitPointerEvent()
                            if (alca) {
                                val q = naFoto(ev.changes.first().position)
                                val minimo = 0.08f
                                pedaco = Rect(
                                    if (esq) q.x.coerceIn(0f, 1 - minimo) else 0f, if (topo) q.y.coerceIn(0f, 1 - minimo) else 0f,
                                    if (dir && !esq) q.x.coerceIn(minimo, 1f) else 1f, if (pe && !topo) q.y.coerceIn(minimo, 1f) else 1f,
                                )
                            } else {
                                val (pan, z) = ev.calculatePan() to ev.calculateZoom()
                                if (pan != Offset.Zero || z != 1f) { mexeu = true; e.moverCorte(pan.x / f.width, pan.y / f.height, z) }
                            }
                            ev.changes.forEach { it.consume() }
                            if (ev.changes.none { it.pressed }) break
                        }
                        pedaco?.let { if (it != Rect(0f, 0f, 1f, 1f)) e.puxarCorte(it.left, it.top, it.right, it.bottom) else pedaco = null }
                        if (mexeu) e.soltar()
                    }
                    else -> {
                        // parado um instante com um dedo: mostra como era, até soltar
                        val parado = try {
                            withTimeout(220) {
                                while (true) {
                                    val ev = awaitPointerEvent()
                                    if (ev.changes.size > 1 || ev.changes.none { it.pressed } || (ev.changes.first().position - dedo.position).getDistance() > viewConfiguration.touchSlop) break
                                }
                            }
                            false
                        } catch (_: PointerEventTimeoutCancellationException) { true }
                        if (parado) e.mostrarOriginal(true)
                        try {
                            while (currentEvent.changes.any { it.pressed }) {
                                val ev = awaitPointerEvent()
                                if (!parado) ampliar(ev.calculateCentroid().takeIf { it != Offset.Unspecified } ?: centro, ev.calculatePan(), ev.calculateZoom())
                                ev.changes.forEach { it.consume() }
                            }
                        } finally { if (parado) e.mostrarOriginal(false) }
                    }
                }
            }
        },
    ) {
        drawImage(img, dstOffset = IntOffset(foto.left.roundToInt(), foto.top.roundToInt()), dstSize = IntSize(foto.width.roundToInt(), foto.height.roundToInt()), filterQuality = FilterQuality.Medium)
        if (e.ferramenta == Ferramenta.Cortar) moldura(foto, pedaco ?: Rect(0f, 0f, 1f, 1f), e.estado.proporcao == 0)
        if (traco.isNotEmpty()) pintura(foto, traco, if (e.ferramenta == Ferramenta.Mascaras) (if (e.estado.aberta?.tipo == "objeto") 1 else 0) else modo, raio)
        if (e.ferramenta == Ferramenta.Mascaras && e.vista == Motor.SEM_MOLDURA) alcas(foto, e.estado)
        if (e.ferramenta == Ferramenta.Moldura && e.vista == Motor.EDITADA) e.estado.textos.getOrNull(e.texto)?.let {
            val c = Size(it.caixa.x * 2 * foto.width + 16.dp.toPx(), it.caixa.y * 2 * foto.height + 8.dp.toPx())
            drawRoundRect(Amarelo, naTela(foto, Offset(it.x, it.y)) - Offset(c.width / 2, c.height / 2), c, androidx.compose.ui.geometry.CornerRadius(8.dp.toPx()), Stroke(1.5.dp.toPx()))
        }
    }
    if (pro && e.ferramenta == Ferramenta.Ajustar) Escopo(e, Modifier.align(Alignment.TopStart).padding(12.dp))
    (e.procurando ?: "Apagando…".takeIf { e.apagando })?.let { Text(it, Modifier.align(Alignment.TopCenter).padding(12.dp).clip(RoundedCornerShape(18.dp)).background(Color(0xE6303030)).padding(16.dp, 8.dp), Color.White, fontSize = 14.sp) }
}

/** Um dedo age na foto; dois ampliam, e aí nada foi feito. Devolve se foi um só. */
private suspend fun AwaitPointerEventScope.arrastar(ampliar: (PointerEvent) -> Unit, mexer: (Offset) -> Unit): Boolean {
    var dois = false
    while (true) {
        val ev = awaitPointerEvent()
        if (ev.changes.count { it.pressed } > 1) dois = true
        if (dois) ampliar(ev)
        else ev.changes.first().let { c -> if (c.positionChanged()) { c.historical.forEach { mexer(it.position) }; mexer(c.position) } }
        ev.changes.forEach { it.consume() }
        if (ev.changes.none { it.pressed }) return !dois
    }
}

private fun naTela(f: Rect, p: Offset) = Offset(f.left + p.x * f.width, f.top + p.y * f.height)

/** As alças da máscara linear ou radial. */
private fun DrawScope.alcas(f: Rect, s: Estado) {
    val p = s.pegas.map { naTela(f, it) }
    if (p.size < 2) return
    val fio = Stroke(1.6.dp.toPx())
    if (p.size == 2) {
        val d = p[1] - p[0]
        val n = Offset(-d.y, d.x) / d.getDistance().coerceAtLeast(1f) * (f.width + f.height)
        for ((q, a) in listOf(p[0] to 1f, p[1] to 0.45f)) drawLine(Color.White.copy(alpha = a), q - n, q + n, fio.width)
        drawLine(Color.White, p[0], p[1], fio.width)
    } else {
        val volta = Path()
        for (k in 0..64) {
            val a = k * Math.PI.toFloat() / 32
            val q = p[0] + (p[1] - p[0]) * kotlin.math.cos(a) + (p[2] - p[0]) * kotlin.math.sin(a)
            if (k == 0) volta.moveTo(q.x, q.y) else volta.lineTo(q.x, q.y)
        }
        drawPath(volta, Color.White, style = fio)
    }
    p.forEachIndexed { i, q ->
        drawCircle(Color.Black.copy(alpha = 0.5f), 11.dp.toPx(), q)
        drawCircle(if (i == 0) Color.White else Amarelo, 9.dp.toPx(), q)
    }
}

private fun DrawScope.moldura(f: Rect, p: Rect, alcas: Boolean) {
    val r = Rect(f.left + p.left * f.width, f.top + p.top * f.height, f.left + p.right * f.width, f.top + p.bottom * f.height)
    val sombra = Color.Black.copy(alpha = 0.6f)
    drawRect(sombra, f.topLeft, Size(f.width, r.top - f.top))
    drawRect(sombra, Offset(f.left, r.bottom), Size(f.width, f.bottom - r.bottom))
    drawRect(sombra, Offset(f.left, r.top), Size(r.left - f.left, r.height))
    drawRect(sombra, Offset(r.right, r.top), Size(f.right - r.right, r.height))
    val fio = Color.White.copy(alpha = 0.55f)
    for (i in 0..3) {
        val (x, y) = (r.left + r.width * i / 3) to (r.top + r.height * i / 3)
        drawLine(fio, Offset(x, r.top), Offset(x, r.bottom), 1.dp.toPx())
        drawLine(fio, Offset(r.left, y), Offset(r.right, y), 1.dp.toPx())
    }
    if (!alcas) return
    val (t, g) = 22.dp.toPx() to 3.dp.toPx()
    for ((x, sx) in listOf(r.left to 1, r.right to -1)) for ((y, sy) in listOf(r.top to 1, r.bottom to -1)) {
        drawLine(Color.White, Offset(x, y), Offset(x + t * sx, y), g, StrokeCap.Square)
        drawLine(Color.White, Offset(x, y), Offset(x, y + t * sy), g, StrokeCap.Square)
    }
    for (y in listOf(r.top, r.bottom)) drawLine(Color.White, Offset(r.center.x - t, y), Offset(r.center.x + t, y), g)
    for (x in listOf(r.left, r.right)) drawLine(Color.White, Offset(x, r.center.y - t), Offset(x, r.center.y + t), g)
}

private fun DrawScope.pintura(f: Rect, traco: List<Offset>, modo: Int, raio: Float) {
    val cor = Color(0xFFFF5A6E)
    val p = traco.map { Offset(f.left + it.x * f.width, f.top + it.y * f.height) }
    if (modo == 0 && p.size < 2 || modo == 2 && p.first() == p.last()) return drawCircle(cor.copy(alpha = 0.55f), raio, p.first())
    val caminho = Path().apply {
        moveTo(p[0].x, p[0].y)
        if (modo == 2) lineTo(p.last().x, p.last().y) else p.drop(1).forEach { lineTo(it.x, it.y) }
        if (modo == 1) close()
    }
    if (modo == 1) {
        drawPath(caminho, cor.copy(alpha = 0.25f))
        drawPath(caminho, cor, style = Stroke(3.dp.toPx(), cap = StrokeCap.Round, join = StrokeJoin.Round))
    } else drawPath(caminho, cor.copy(alpha = 0.55f), style = Stroke(raio * 2, cap = StrokeCap.Round, join = StrokeJoin.Round))
}
