// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.rememberScrollableState
import androidx.compose.foundation.gestures.scrollable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.roundToInt
import kotlin.math.sin

/** Cinza dos textos secundários do editor. */
val Cinza = Color(0xFFA3A3A3)

/** Onde ficam o nome e os botões de cada faixa: [lado] zero os põe em cima da onda. */
class MedidaFaixa(val lado: Dp, val alto: Dp, val comVolume: Boolean)

/** De uma barra da onda até a outra. */
val PASSO_ONDA = 4.dp

/** A onda em barrinhas, como no Gravador da Samsung: o máximo mais claro nas pontas, o médio cheio. [valor] dá os dois no trecho que começa em x. */
fun DrawScope.desenharOnda(cor: Color, de: Float, ate: Float, valor: (Float) -> Pair<Float, Float>) {
    val passo = PASSO_ONDA.toPx()
    val grossa = 2.2.dp.toPx()
    val meio = size.height / 2
    val alto = meio * 0.94f - grossa / 2
    var x = de
    while (x < ate) {
        val c = x + passo / 2
        if (c in grossa / 2..size.width - grossa / 2) {
            val (maior, media) = valor(x)
            val (a, b) = maior.coerceAtMost(1f) * alto to media.coerceAtMost(1f) * alto
            // parado, sobra um ponto
            drawLine(cor.copy(alpha = cor.alpha * 0.5f), Offset(c, meio - a), Offset(c, meio + a + 0.1f), grossa, StrokeCap.Round)
            drawLine(cor, Offset(c, meio - b), Offset(c, meio + b + 0.1f), grossa, StrokeCap.Round)
        }
        x += passo
    }
}

/** A agulha, que some aos poucos nas pontas. */
fun DrawScope.desenharAgulha(cor: Color, x: Float, de: Float, ate: Float) {
    if (ate <= de) return
    drawLine(Brush.verticalGradient(0f to cor.copy(alpha = 0f), 0.12f to cor, 0.88f to cor, 1f to cor.copy(alpha = 0f), startY = de, endY = ate), Offset(x, de), Offset(x, ate), 2.5.dp.toPx())
}

/** As faixas com a régua e a agulha. Um toque escolhe, segurar e arrastar marca um trecho, dois dedos mudam o zoom. */
@Composable
fun LinhaAudio(e: EdicaoAudio, medida: MedidaFaixa, mod: Modifier, menu: (FaixaSom) -> Unit, embaixo: @Composable () -> Unit) = BoxWithConstraints(mod.clipToBounds().testTag("faixas")) {
    val d = LocalDensity.current
    val pista = maxWidth - medida.lado
    LaunchedEffect(pista) { e.medir(pista.value) }
    if (e.escala == 0f) return@BoxWithConstraints
    val porPx by rememberUpdatedState(e.escala / d.density)
    val rola = rememberScrollableState { dx -> if (e.rolar((-dx * porPx).toLong())) dx else 0f }
    val altura = rememberScrollState()
    var fim by remember { mutableIntStateOf(0) }

    Column(
        Modifier.fillMaxSize().pointerInput(e) {
            awaitEachGesture {
                awaitFirstDown(false, PointerEventPass.Initial)
                do {
                    val ev = awaitPointerEvent(PointerEventPass.Initial)
                    if (ev.changes.count { it.pressed } > 1) {
                        val lado = medida.lado.toPx()
                        val z = ev.calculateZoom()
                        if (z != 1f) e.ampliar(z, ((ev.calculateCentroid().x - lado) / (size.width - lado)).coerceIn(0f, 1f))
                        ev.changes.forEach { it.consume() }
                    }
                } while (ev.changes.any { it.pressed })
            }
        }.scrollable(rola, Orientation.Horizontal),
    ) {
        ReguaTempo(e, Modifier.padding(start = medida.lado).fillMaxWidth().height(28.dp))
        Column(Modifier.weight(1f, false).verticalScroll(altura)) {
            Column(Modifier.onSizeChanged { fim = it.height }, Arrangement.spacedBy(6.dp)) {
                e.mesa.faixas.forEach { f ->
                    if (medida.lado == 0.dp) Column {
                        CabecaEmCima(e, f, menu)
                        Pista(e, f, Modifier.fillMaxWidth().height(medida.alto))
                    } else Row(Modifier.height(medida.alto)) {
                        CabecaDoLado(e, f, medida, menu)
                        Pista(e, f, Modifier.weight(1f).fillMaxHeight())
                    }
                }
            }
            embaixo()
        }
    }
    // a agulha passa por cima de tudo, sem tomar o toque de ninguém
    Canvas(Modifier.fillMaxSize().semantics { contentDescription = "Agulha em ${tempoSom(e.pos)}" }) {
        val lado = medida.lado.toPx()
        val x = lado + (e.pos - e.desde) / porPx
        val base = (28.dp.toPx() + fim - altura.value).coerceAtMost(size.height)
        if (x >= lado - 1 && x <= size.width + 1 && base > 28.dp.toPx()) {
            drawLine(Brush.verticalGradient(0.9f to Color.White, 1f to Color.Transparent, startY = 22.dp.toPx(), endY = base), Offset(x, 22.dp.toPx()), Offset(x, base), 2.dp.toPx())
            drawCircle(Color.White, 5.dp.toPx(), Offset(x, 22.dp.toPx()))
        }
    }
}

@Composable
private fun ReguaTempo(e: EdicaoAudio, mod: Modifier) {
    val letras = rememberTextMeasurer()
    val d = LocalDensity.current
    val porPx by rememberUpdatedState(e.escala / d.density)
    Canvas(
        mod.clipToBounds().pointerInput(e) { detectTapGestures { e.ir(e.desde + (it.x * porPx).toLong()) } }
            .pointerInput(e) { detectHorizontalDragGestures { c, _ -> c.consume(); e.passar(e.desde + (c.position.x.coerceIn(0f, size.width.toFloat()) * porPx).toLong()) } }
            .semantics {
                contentDescription = "Régua do tempo"
                progressBarRangeInfo = ProgressBarRangeInfo(e.pos / TAXA.toFloat(), 0f..(e.mesa.duracao / TAXA.toFloat()).coerceAtLeast(0.1f))
                setProgress { e.ir((it * TAXA).toLong()); true }
            },
    ) {
        val segundo = TAXA / porPx
        val passo = PASSOS.firstOrNull { it * segundo >= 78.dp.toPx() } ?: PASSOS.last()
        var i = (e.desde / TAXA.toFloat() / passo).toInt()
        while (true) {
            val x = i * passo * segundo - e.desde / porPx
            if (x > size.width) break
            if (x >= -1) {
                drawLine(Color(0xFF4A4A4A), Offset(x, 0f), Offset(x, 22.dp.toPx()), 1.dp.toPx())
                val s = i * passo
                val t = "%d:%02d".format((s / 60).toInt(), (s % 60).toInt()) + if (passo < 1f) ",%02d".format((s * 100).roundToInt() % 100).trimEnd('0').let { if (it == ",") ",0" else it } else ""
                if (x < size.width - 34.dp.toPx()) drawText(letras, t, Offset(x + 5.dp.toPx(), 0f), TextStyle(Cinza, 12.sp))
            }
            i++
        }
    }
}

private val PASSOS = listOf(0.01f, 0.02f, 0.05f, 0.1f, 0.2f, 0.5f, 1f, 2f, 5f, 10f, 15f, 30f, 60f, 120f, 300f, 600f, 1800f, 3600f)

@Composable
private fun BotaoFaixa(letra: String, nome: String, sim: Boolean, f: () -> Unit) = Box(
    Modifier.width(44.dp).height(40.dp).clickable(role = Role.Switch, onClick = f).semantics { contentDescription = nome; selected = sim }, Alignment.Center,
) {
    Box(Modifier.width(38.dp).height(30.dp).background(if (sim) Color.White else Color(0xFF303030), CircleShape), Alignment.Center) { Text(letra, color = if (sim) Color.Black else Color(0xFFD0D0D0), fontSize = 13.sp, fontWeight = FontWeight.Bold) }
}

@Composable
private fun BotoesFaixa(e: EdicaoAudio, f: FaixaSom) {
    BotaoFaixa("M", if (f.mudo) "Ligar o som de ${f.nome}" else "Deixar ${f.nome} muda", f.mudo) { e.fazer(acao("mudo", "id" to f.id, "valor" to !f.mudo)) }
    BotaoFaixa("S", if (f.solo) "Tocar todas as faixas" else "Tocar só ${f.nome}", f.solo) { e.fazer(acao("solo", "id" to f.id, "valor" to !f.solo)) }
}

@Composable
private fun CabecaEmCima(e: EdicaoAudio, f: FaixaSom, menu: (FaixaSom) -> Unit) = Row(Modifier.fillMaxWidth().height(40.dp), verticalAlignment = Alignment.CenterVertically) {
    Row(
        Modifier.weight(1f).fillMaxHeight().clip(RoundedCornerShape(12.dp)).clickable(onClickLabel = "Opções da faixa", role = Role.Button) { e.escolherFaixa(f.id); menu(f) }.padding(start = 2.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
    ) {
        Box(Modifier.size(9.dp).background(f.cor.onda, CircleShape))
        Text(f.nome, Modifier.weight(1f, false), if (f.toca) Color.White else Cinza, fontSize = 14.sp, fontWeight = if (e.faixa == f.id) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(decibeis(f.ganho), color = Cinza, fontSize = 13.sp, maxLines = 1)
        if (f.efeitos.any { it.ligado }) Icone("efeito", "Com efeitos", 16.dp, Cinza)
        Icone("abaixo", null, 14.dp, Cinza)
    }
    BotoesFaixa(e, f)
}

@Composable
private fun CabecaDoLado(e: EdicaoAudio, f: FaixaSom, m: MedidaFaixa, menu: (FaixaSom) -> Unit) = Column(Modifier.width(m.lado).fillMaxHeight().padding(start = 8.dp, end = 6.dp), Arrangement.Center) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Row(
            Modifier.weight(1f).height(40.dp).clip(RoundedCornerShape(12.dp)).clickable(onClickLabel = "Opções da faixa", role = Role.Button) { e.escolherFaixa(f.id); menu(f) }.padding(horizontal = 4.dp),
            Arrangement.spacedBy(7.dp), Alignment.CenterVertically,
        ) {
            Box(Modifier.size(9.dp).background(f.cor.onda, CircleShape))
            Text(f.nome, color = if (f.toca) Color.White else Cinza, fontSize = 14.sp, fontWeight = if (e.faixa == f.id) FontWeight.SemiBold else FontWeight.Normal, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        BotoesFaixa(e, f)
    }
    if (m.comVolume) {
        Deslizante("Volume de ${f.nome}", lugarDe(f.ganho), f.cor.onda, Modifier.fillMaxWidth().padding(horizontal = 4.dp), { e.arrastar(acao("ganho_faixa", "id" to f.id, "valor" to (dbDe(it) * 2).roundToInt() / 2.0)) }, e::soltar)
        Text(decibeis(f.ganho), Modifier.padding(horizontal = 4.dp), Cinza, fontSize = 12.sp)
    }
}

/** Barra de volume, de 0 a 1. */
@Composable
fun Deslizante(nome: String, v: Float, cor: Color, mod: Modifier, mudar: (Float) -> Unit, soltar: () -> Unit) {
    val muda by rememberUpdatedState(mudar)
    val solta by rememberUpdatedState(soltar)
    Canvas(
        mod.height(36.dp).semantics {
            contentDescription = nome
            progressBarRangeInfo = ProgressBarRangeInfo(v, 0f..1f)
            setProgress { muda(it); solta(); true }
        }.pointerInput(nome) { detectTapGestures { muda((it.x / size.width).coerceIn(0f, 1f)); solta() } }
            .pointerInput(nome) { detectHorizontalDragGestures(onDragEnd = { solta() }, onDragCancel = { solta() }) { c, _ -> c.consume(); muda((c.position.x / size.width).coerceIn(0f, 1f)) } },
    ) {
        val y = size.height / 2
        val r = 7.dp.toPx()
        val x = r + (size.width - 2 * r) * v
        drawLine(Color(0xFF3B3B3B), Offset(r, y), Offset(size.width - r, y), 4.dp.toPx(), StrokeCap.Round)
        drawLine(cor, Offset(r, y), Offset(x, y), 4.dp.toPx(), StrokeCap.Round)
        drawCircle(Color.White, r, Offset(x, y))
    }
}

@Composable
private fun Pista(e: EdicaoAudio, f: FaixaSom, mod: Modifier) = BoxWithConstraints(mod.clipToBounds().background(Color(0x14FFFFFF))) {
    val d = LocalDensity.current
    val porPx by rememberUpdatedState(e.escala / d.density)
    val agora by rememberUpdatedState(f)
    val toque = LocalHapticFeedback.current
    fun quando(x: Float) = e.desde + (x * porPx).toLong()
    fun x(t: Long) = with(d) { ((t - e.desde) / porPx).toDp() }
    val larga = maxWidth

    Box(
        Modifier.fillMaxSize()
            .semantics { contentDescription = "Som da faixa ${f.nome}" }
            .pointerInput(e, f.id) {
                detectTapGestures { p ->
                    val t = quando(p.x)
                    val q = agora.pedacos.find { t in it.inicio until it.fim }
                    if (q != null) e.escolherPedaco(q.id) else { e.escolherFaixa(f.id); e.largar() }
                    e.ir(t)
                }
            }
            .pointerInput(e, f.id) {
                var de = 0L
                detectDragGesturesAfterLongPress({ de = quando(it.x); e.marcar(f.id, de, de); toque.performHapticFeedback(HapticFeedbackType.LongPress) }) { c, _ ->
                    c.consume()
                    e.marcar(f.id, de, quando(c.position.x.coerceIn(0f, size.width.toFloat())))
                }
            }
            // com o mouse não precisa segurar
            .pointerInput(e, f.id) {
                awaitEachGesture {
                    val c = awaitFirstDown(false)
                    if (c.type != PointerType.Mouse) return@awaitEachGesture
                    var andou = 0f
                    while (true) {
                        val m = awaitPointerEvent().changes.firstOrNull { it.id == c.id } ?: break
                        if (!m.pressed) break
                        andou += abs(m.positionChange().x)
                        if (andou > 6.dp.toPx()) { m.consume(); e.marcar(f.id, quando(c.position.x), quando(m.position.x.coerceIn(0f, size.width.toFloat()))) }
                    }
                }
            },
    ) {
        f.pedacos.forEach { p -> if (x(p.fim) > 0.dp && x(p.inicio) < larga) DesenhoPedaco(e, f, p, larga) }
    }
    // os botões de aparar e levar ficam por cima do pedaço escolhido
    val p = f.pedacos.find { it.id == e.pedaco }
    if (p != null && x(p.fim) >= 0.dp && x(p.inicio) <= larga) {
        Puxador("Aparar o começo", x(p.inicio), true, p.id, { p.inicio }, e) { t -> e.arrastar(acao("aparar", "id" to p.id, "ponta" to "inicio", "em" to t)) }
        Puxador("Aparar o fim", x(p.fim), false, p.id, { p.fim }, e) { t -> e.arrastar(acao("aparar", "id" to p.id, "ponta" to "fim", "em" to t)) }
        val (a, b) = maxOf(x(p.inicio), 0.dp) to minOf(x(p.fim), larga)
        if (b - a > 76.dp) Levar(e, p, (a + b) / 2)
    }
    val t = e.trecho
    if (t != null && e.faixa == f.id && x(t.second) >= 0.dp && x(t.first) <= larga) {
        val (a, b) = maxOf(x(t.first), (-20).dp) to minOf(x(t.second), larga + 20.dp)
        Box(Modifier.offset(a).wrapContentWidth(Alignment.Start, true).requiredWidth(b - a).fillMaxHeight().background(Color(0x47FFFFFF)).border(1.5.dp, Amarelo).semantics { contentDescription = "Trecho de ${tempoSom(t.first)} a ${tempoSom(t.second)}" })
        Puxador("Começo do trecho", x(t.first), true, 0, { e.trecho?.first ?: 0 }, e, { }) { v -> e.trecho?.let { if (v < it.second - 480) e.marcar(f.id, v, it.second) } }
        Puxador("Fim do trecho", x(t.second), false, 0, { e.trecho?.second ?: 0 }, e, { }) { v -> e.trecho?.let { if (v > it.first + 480) e.marcar(f.id, it.first, v) } }
    }
}

@Composable
private fun DesenhoPedaco(e: EdicaoAudio, f: FaixaSom, p: Pedaco, larga: Dp) {
    val sim = e.pedaco == p.id
    Canvas(Modifier.fillMaxSize().alpha(if (f.toca) 1f else 0.45f)) {
        val porPx = e.escala / density
        val a = (p.inicio - e.desde) / porPx
        val b = (p.fim - e.desde) / porPx
        val canto = CornerRadius(10.dp.toPx())
        // fora da tela o retângulo não precisa ir longe
        val (va, vb) = a.coerceAtLeast(-30.dp.toPx()) to b.coerceAtMost(size.width + 30.dp.toPx())
        drawRoundRect(f.cor.fundo, Offset(va, 0f), Size(vb - va, size.height), canto)
        val (de, ate) = a.coerceAtLeast(0f) to b.coerceAtMost(size.width)
        // do começo do arquivo até a esquerda da tela
        fun fonte(x: Float) = p.entrada + e.desde - p.inicio + (x * porPx).toLong()
        val o = e.onda(p, fonte(0f), fonte(size.width), (larga.value / 1.5f).toInt().coerceAtLeast(1))
        if (o != null) {
            val g = Math.pow(10.0, p.ganho / 20.0).toFloat() * if (p.ganho <= -60f) 0f else 1f
            val porColuna = (o.ate - o.de).toFloat() / o.colunas
            val passo = PASSO_ONDA.toPx()
            // as barras andam junto com o som: a primeira cai sempre num múltiplo do passo
            val salto = (passo * porPx).toLong().coerceAtLeast(1)
            val primeira = de + (Math.floorMod(-fonte(de), salto)) / porPx - passo
            desenharOnda(f.cor.onda, maxOf(primeira, de), ate - passo * 0.6f) { x ->
                val s = fonte(x)
                val (i, j) = ((s - o.de) / porColuna).toInt() to ((s + passo * porPx - o.de) / porColuna).toInt()
                var maior = 0f
                var media = 0f
                for (c in i..maxOf(i, minOf(j, i + 32) - 1)) if (c in 0 until o.colunas) { maior = maxOf(maior, o.maior(c)); media = maxOf(media, o.media(c)) }
                val t = s - p.entrada
                val k = g * subida(t, p.sobe) * subida(p.duracao - t, p.desce)
                maior * k to media * k
            }
        }
        // a subida e a descida, em linha
        for ((x0, x1) in listOf(a to a + p.sobe / porPx, b to b - p.desce / porPx)) if (x0 != x1) {
            val c = Path()
            for (i in 0..20) { val v = subida(i.toLong(), 20); val x = x0 + (x1 - x0) * i / 20; if (i == 0) c.moveTo(x, size.height * (1 - v)) else c.lineTo(x, size.height * (1 - v)) }
            drawPath(c, Color.White.copy(alpha = 0.8f), style = Stroke(1.5.dp.toPx()))
        }
        if (sim) drawRoundRect(Amarelo, Offset(va, 0f), Size(vb - va, size.height), canto, Stroke(2.5.dp.toPx()))
    }
    Box(Modifier.semantics { contentDescription = "Som ${p.nome}, ${tempoSom(p.duracao)}"; selected = sim })
}

private fun subida(t: Long, total: Long) = if (total <= 0 || t >= total) 1f else sin((t.coerceAtLeast(0) / total.toFloat()) * PI.toFloat() / 2).let { it * it }

/** Uma alça amarela que anda no tempo. Fica do lado de dentro, para caber na borda da tela. */
@Composable
private fun Puxador(nome: String, em: Dp, comeco: Boolean, sem: Long, de: () -> Long, e: EdicaoAudio, soltar: () -> Unit = e::soltar, mudar: (Long) -> Unit) {
    val d = LocalDensity.current
    val porPx by rememberUpdatedState(e.escala / d.density)
    val muda by rememberUpdatedState(mudar)
    val onde by rememberUpdatedState(de)
    Box(
        Modifier.offset(if (comeco) em - 7.dp else em - 29.dp).width(36.dp).fillMaxHeight().zIndex(3f)
            .pointerInput(sem, comeco, nome) {
                var t = 0f
                var base = 0L
                detectHorizontalDragGestures({ t = 0f; base = onde(); e.pausar() }, soltar, soltar) { c, dx ->
                    c.consume()
                    t += dx
                    val v = base + (t * porPx).toLong()
                    muda(e.ima(v, sem, (8.dp.toPx() * porPx).toLong()) ?: v)
                }
            }.semantics { contentDescription = nome; role = Role.Button },
        if (comeco) Alignment.CenterStart else Alignment.CenterEnd,
    ) {
        Box(Modifier.width(14.dp).fillMaxHeight().padding(vertical = 1.dp).background(Amarelo, RoundedCornerShape(7.dp)), Alignment.Center) { Box(Modifier.width(2.dp).height(18.dp).background(Color.Black)) }
    }
}

/** O pegador do pedaço escolhido: arrastar leva o som no tempo. */
@Composable
private fun Levar(e: EdicaoAudio, p: Pedaco, em: Dp) {
    val d = LocalDensity.current
    val porPx by rememberUpdatedState(e.escala / d.density)
    val agora by rememberUpdatedState(p)
    Box(
        Modifier.offset(em - 28.dp).width(56.dp).height(36.dp).zIndex(4f)
            .pointerInput(p.id) {
                var x = 0f
                var base = 0L
                detectHorizontalDragGestures({ x = 0f; base = agora.inicio; e.pausar() }, { e.soltar() }, { e.soltar() }) { c, dx ->
                    c.consume()
                    x += dx
                    val v = base + (x * porPx).toLong()
                    val perto = (8.dp.toPx() * porPx).toLong()
                    val certo = e.ima(v, p.id, perto) ?: e.ima(v + p.duracao, p.id, perto)?.minus(p.duracao) ?: v
                    e.mesa.faixas.find { f -> f.pedacos.any { it.id == p.id } }?.let { e.arrastar(acao("mover", "id" to p.id, "faixa" to it.id, "inicio" to certo)) }
                }
            }.semantics { contentDescription = "Levar o som"; role = Role.Button },
        Alignment.TopCenter,
    ) {
        Row(Modifier.padding(top = 5.dp).width(40.dp).height(16.dp).background(Amarelo, CircleShape), Arrangement.spacedBy(4.dp, Alignment.CenterHorizontally), Alignment.CenterVertically) { repeat(3) { Box(Modifier.size(3.dp).background(Color.Black, CircleShape)) } }
    }
}

/** O projeto inteiro em miniatura, com a parte à vista marcada. Tocar ou arrastar leva a vista. */
@Composable
fun MapaSom(e: EdicaoAudio, mod: Modifier) {
    val total by rememberUpdatedState(e.mesa.duracao.coerceAtLeast(1))
    fun leva(x: Float, w: Int) { val meio = (x / w * total).toLong(); e.rolar(meio - e.vista / 2 - e.desde) }
    Canvas(
        mod.height(40.dp).clip(RoundedCornerShape(10.dp)).background(Color(0xFF161616)).semantics { contentDescription = "Mapa do projeto" }
            .pointerInput(e) { detectTapGestures { leva(it.x, size.width) } }
            .pointerInput(e) { detectHorizontalDragGestures { c, _ -> c.consume(); leva(c.position.x, size.width) } },
    ) {
        e.mapa?.let { o -> desenharOnda(Color(0xFF8E8E8E), 0f, size.width) { x -> val i = (x / size.width * o.colunas).toInt().coerceIn(0, o.colunas - 1); o.maior(i) to o.media(i) } }
        val (a, b) = e.desde / total.toFloat() to minOf(1f, (e.desde + e.vista) / total.toFloat())
        val r = CornerRadius(10.dp.toPx())
        val f = 1.dp.toPx()
        drawRoundRect(Color(0x1AFFFFFF), Offset(size.width * a, 0f), Size(size.width * (b - a), size.height), r)
        drawRoundRect(Color.White, Offset(size.width * a + f, f), Size((size.width * (b - a) - 2 * f).coerceAtLeast(4f), size.height - 2 * f), r, Stroke(2.dp.toPx()))
        val x = size.width * (e.pos / total.toFloat())
        drawLine(Color.White.copy(alpha = 0.7f), Offset(x, 4.dp.toPx()), Offset(x, size.height - 4.dp.toPx()), 1.dp.toPx())
    }
}
