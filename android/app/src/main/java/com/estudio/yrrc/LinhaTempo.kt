// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.foundation.gestures.detectDragGesturesAfterLongPress
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.gestures.scrollable
import androidx.compose.foundation.gestures.rememberScrollableState
import androidx.compose.foundation.gestures.Orientation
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
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import kotlinx.coroutines.delay
import kotlin.math.floor
import kotlin.math.roundToInt

private val ALTO = 56.dp
private val BAIXO = 32.dp

/**
 * A linha do tempo do Estúdio da Samsung: a agulha fica parada no meio e o filme corre embaixo dela.
 * Um toque escolhe; as pontas do escolhido aparam; segurar e arrastar muda de lugar; dois dedos mudam o zoom.
 */
@Composable
fun LinhaTempo(e: EdicaoVideo, mais: () -> Unit, mod: Modifier) = BoxWithConstraints(mod.clipToBounds().testTag("linha")) {
    val f = e.filme
    val d = LocalDensity.current
    val toque = LocalHapticFeedback.current
    /** Largura de um segundo. */
    var seg by rememberSaveable { mutableFloatStateOf(48f) }
    val pxUs = with(d) { seg.dp.toPx() } / SEGUNDO
    val zoom by rememberUpdatedState(pxUs)
    val meio = maxWidth / 2
    fun x(us: Long) = with(d) { ((us - e.pos) * pxUs).toDp() }

    val rola = rememberScrollableState { dx -> val antes = e.pos; e.ir(antes - (dx / zoom).toLong()); if (e.pos == antes && dx != 0f) 0f else dx }
    // rolar com o dedo, e o embalo depois dele, só procura quadros
    LaunchedEffect(rola.isScrollInProgress) { if (rola.isScrollInProgress) e.passar(true) else if (!e.tocando) e.passar(false) }

    Box(
        Modifier.fillMaxSize()
            .pointerInput(Unit) {
                awaitEachGesture {
                    awaitFirstDown(false, PointerEventPass.Initial)
                    do {
                        val ev = awaitPointerEvent(PointerEventPass.Initial)
                        if (ev.changes.count { it.pressed } > 1) {
                            seg = (seg * ev.calculateZoom()).coerceIn(4f, 400f)
                            ev.changes.forEach { it.consume() }
                        }
                    } while (ev.changes.any { it.pressed })
                }
            }
            .scrollable(rola, Orientation.Horizontal)
            // sem clickable: ele juntaria a linha do tempo inteira num botão só para o leitor de tela
            .pointerInput(e) { detectTapGestures { e.escolher(0) } },
    ) {
        Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(top = 22.dp, bottom = 6.dp), Arrangement.spacedBy(6.dp)) {
            for (l in linhas(f.textos)) Faixa(BAIXO) { l.forEach { Solto(e, it, (it as Texto).texto.replace('\n', ' '), Color(0xFF5A4A8A), meio + x(it.inicio), x(it.fim) - x(it.inicio), pxUs) } }
            Faixa(ALTO) { Fila(e, meio, pxUs, seg) }
            for (l in linhas(f.sons)) Faixa(BAIXO) { l.forEach { Solto(e, it, (it as Som).nome, Color(0xFF1F5C4A), meio + x(it.inicio), x(it.fim) - x(it.inicio), pxUs) } }
            if (f.sons.isEmpty()) Box(Modifier.fillMaxWidth().height(BAIXO).background(Color(0xFF141414)))
        }
        // régua
        Canvas(Modifier.fillMaxWidth().height(20.dp)) {
            val passo = listOf(1, 2, 5, 10, 30, 60, 300).first { it * seg >= 26 || it == 300 }
            val segundo = pxUs * SEGUNDO
            var s = (floor((e.pos.toFloat() / SEGUNDO - size.width / 2 / segundo) / passo).toInt() * passo).coerceAtLeast(0)
            while (true) {
                val px = size.width / 2 + s * segundo - e.pos * pxUs
                if (px > size.width || s * SEGUNDO > f.duracao + 5 * SEGUNDO) break
                val forte = s / passo % 2 == 0
                drawCircle(Color.White.copy(alpha = if (forte) 0.7f else 0.35f), (if (forte) 1.8.dp else 1.2.dp).toPx(), Offset(px, 11.dp.toPx()))
                s += passo
            }
        }
        // agulha
        Canvas(Modifier.fillMaxHeight().width(12.dp).align(Alignment.TopCenter).semantics { contentDescription = "Agulha em ${tempo(e.pos)}" }) {
            drawLine(Color.White, Offset(size.width / 2, 4.dp.toPx()), Offset(size.width / 2, size.height), 2.dp.toPx(), StrokeCap.Round)
        }
        Box(
            Modifier.align(Alignment.TopStart).padding(start = 12.dp, top = 22.dp + if (f.textos.isEmpty()) 6.dp else 0.dp).size(44.dp).clip(RoundedCornerShape(14.dp)).background(Color(0xF0303030))
                .clickable(role = Role.Button) { toque.performHapticFeedback(HapticFeedbackType.ContextClick); mais() },
            Alignment.Center,
        ) { Icone("mais", "Adicionar vídeos ou fotos", 24.dp, Color.White) }
    }
}

@Composable
private fun Faixa(alto: Dp, conteudo: @Composable () -> Unit) = Box(Modifier.fillMaxWidth().height(alto)) { conteudo() }

@Composable
private fun Fila(e: EdicaoVideo, meio: Dp, pxUs: Float, seg: Float) = BoxWithConstraints(Modifier.fillMaxSize()) {
    val f = e.filme
    val tela = maxWidth
    val d = LocalDensity.current
    val toque = LocalHapticFeedback.current
    val us by rememberUpdatedState(pxUs)
    var leva by remember { mutableLongStateOf(0L) }
    var anda by remember { mutableFloatStateOf(0f) }
    fun x(t: Long) = with(d) { ((t - e.pos) * pxUs).toDp() }
    /** Lugar da fila em que o clipe levado cai: conta os outros cujo meio já ficou para trás. */
    fun vaga(c: Clipe): Int { val m = (c.inicio + c.fim) / 2 + (anda / us).toLong(); return e.filme.clipes.count { it.id != c.id && (it.inicio + it.fim) / 2 < m } }

    f.clipes.forEachIndexed { i, c ->
        val (a, larg) = meio + x(c.inicio) to x(c.fim) - x(c.inicio)
        val levado = c.id == leva
        if (!levado && (a > tela || a + larg < 0.dp)) return@forEachIndexed
        val sim = e.escolhido == c.id
        val agora by rememberUpdatedState(c)
        Box(
            Modifier.offset { IntOffset(a.roundToPx() + if (levado) anda.roundToInt() else 0, 0) }.wrapContentWidth(Alignment.Start, true).requiredWidth(larg).fillMaxHeight()
                .zIndex(if (levado) 2f else if (sim) 1f else 0f).alpha(if (levado) 0.75f else 1f).padding(horizontal = 1.dp).clip(RoundedCornerShape(10.dp)).background(Color(0xFF303030))
                .pointerInput(c.id) {
                    detectDragGesturesAfterLongPress(
                        { leva = c.id; anda = 0f; e.pausar(); e.escolher(c.id); toque.performHapticFeedback(HapticFeedbackType.LongPress) },
                        { val n = vaga(agora); val de = e.filme.clipes.indexOfFirst { it.id == c.id }; leva = 0; if (n != de) e.fazer(acao("ordenar", "id" to c.id, "indice" to n)) },
                        { leva = 0 },
                    ) { m, q -> m.consume(); anda += q.x }
                }
                .clickable(role = Role.Button) { e.escolher(if (sim) 0 else c.id) }
                .semantics { contentDescription = "Clipe ${i + 1}, ${c.nome}, ${tempo(c.fim - c.inicio)}"; selected = sim },
        ) {
            Miniaturas(e, c, a, larg, tela, seg)
            val selos = listOfNotNull(if (c.velocidade != 1.0) "%.2f×".format(c.velocidade).replace(",00", "").replace(".00", "") else null, if (c.mudo && c.temSom) "Mudo" else null)
            if (selos.isNotEmpty() && larg > 40.dp) Text(selos.joinToString("  "), Modifier.padding(6.dp).clip(RoundedCornerShape(8.dp)).background(Color(0xAA000000)).padding(6.dp, 1.dp), Color.White, fontSize = 11.sp, maxLines = 1)
            if (sim) Box(Modifier.fillMaxSize().border(3.dp, Amarelo, RoundedCornerShape(10.dp)))
        }
        if (sim && leva == 0L) Pontas(e, c, a, larg, ALTO, us)
    }
    // onde o clipe levado vai cair
    f.clipes.find { it.id == leva }?.let { c ->
        val n = vaga(c)
        val de = f.clipes.indexOf(c)
        if (n != de) Box(Modifier.offset(meio + x(if (n > de) f.clipes[n].fim else f.clipes[n].inicio) - 2.dp).width(4.dp).fillMaxHeight().zIndex(3f).background(Amarelo, CircleShape))
    }
    // as passagens, entre um clipe e outro
    if (leva == 0L) f.clipes.drop(1).forEach { c ->
        val a = meio + x(c.inicio)
        if (a > (-24).dp && a < tela + 24.dp && e.escolhido != c.id && x(c.fim) - x(c.inicio) > 30.dp) Box(
            Modifier.offset(a - 12.dp).align(Alignment.CenterStart).size(24.dp).zIndex(1.5f).clip(CircleShape).background(if (c.passagem > 0) Amarelo else Color(0xE6FFFFFF))
                .clickable(role = Role.Button) { e.fazer(acao("passagem", "id" to c.id, "valor" to if (c.passagem > 0) 0 else SEGUNDO)) },
            Alignment.Center,
        ) {
            Box(Modifier.width(2.dp).height(10.dp).background(Color.Black))
            Box(Modifier.semantics { contentDescription = if (c.passagem > 0) "Tirar passagem" else "Pôr passagem pelo preto" })
        }
    }
}

@Composable
private fun Miniaturas(e: EdicaoVideo, c: Clipe, a: Dp, larg: Dp, tela: Dp, seg: Float) {
    val (w, h) = if (c.giro % 2 == 1) c.altura to c.largura else c.largura to c.altura
    val lado = (ALTO * w.coerceAtLeast(1) / h.coerceAtLeast(1)).coerceIn(24.dp, 140.dp)
    // o intervalo dobra ou cai pela metade: mudar pouco o zoom reaproveita as miniaturas
    val passo = if (c.foto) Long.MAX_VALUE else {
        val s = lado.value / seg * c.velocidade
        var p = 0.5
        while (p < s) p *= 2
        (p * SEGUNDO).toLong()
    }
    val de = floor(((-a) / lado).coerceAtLeast(0f)).toInt()
    var i = de
    while (lado * i < larg && a + lado * i < tela) {
        val t = c.entrada + ((lado.value * i) / seg * SEGUNDO * c.velocidade).toLong()
        val m = e.miniatura(c, if (c.foto) 0 else t / passo * passo)
        if (m != null) Image(m, null, Modifier.offset(lado * i).wrapContentWidth(Alignment.Start, true).requiredWidth(lado).fillMaxHeight(), contentScale = ContentScale.Crop)
        i++
    }
}

/** Som ou texto: fica onde o dedo soltar. */
@Composable
private fun Solto(e: EdicaoVideo, i: Item, nome: String, fundo: Color, a: Dp, larg: Dp, pxUs: Float) {
    val sim = e.escolhido == i.id
    val us by rememberUpdatedState(pxUs)
    val toque = LocalHapticFeedback.current
    Box(
        Modifier.offset(a).wrapContentWidth(Alignment.Start, true).requiredWidth(larg.coerceAtLeast(6.dp)).fillMaxHeight().clip(RoundedCornerShape(9.dp)).background(fundo)
            .then(if (sim) Modifier.border(2.5.dp, Amarelo, RoundedCornerShape(9.dp)) else Modifier)
            .pointerInput(i.id) {
                var anda = 0f
                var de = 0L to 0L
                detectDragGesturesAfterLongPress(
                    { anda = 0f; e.pausar(); e.escolher(i.id); e.filme.item(i.id)?.let { de = it.inicio to it.fim }; toque.performHapticFeedback(HapticFeedbackType.LongPress) }, { e.soltar() }, { e.soltar() },
                ) { m, q ->
                    m.consume()
                    anda += q.x
                    val delta = (anda / us).toLong()
                    val perto = (8.dp.toPx() / us).toLong()
                    val certo = gruda(e, i.id, de.first + delta, perto)?.minus(de.first) ?: gruda(e, i.id, de.second + delta, perto)?.minus(de.second) ?: delta
                    e.arrastar(acao("mover", "id" to i.id, "delta" to certo))
                }
            }
            .clickable(role = Role.Button) { e.escolher(if (sim) 0 else i.id) }.semantics { selected = sim },
        Alignment.CenterStart,
    ) { Text(nome, Modifier.padding(horizontal = 12.dp), Color.White, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis) }
    if (sim) Pontas(e, i, a, larg, BAIXO, us)
}

/** Encaixa nas pontas dos outros itens e na agulha. */
private fun gruda(e: EdicaoVideo, id: Long, t: Long, perto: Long): Long? =
    listOfNotNull(e.ima(t, id, perto), e.pos.takeIf { kotlin.math.abs(it - t) <= perto }).minByOrNull { kotlin.math.abs(it - t) }

/** As duas alças do item escolhido, do lado de fora dele para o dedo não cobrir a imagem. */
@Composable
private fun Pontas(e: EdicaoVideo, i: Item, a: Dp, larg: Dp, alto: Dp, pxUs: Float) {
    val us by rememberUpdatedState(pxUs)
    for (inicio in listOf(true, false)) Box(
        Modifier.offset(if (inicio) a - 26.dp else a + larg - 6.dp).width(32.dp).height(alto).zIndex(4f)
            .pointerInput(i.id, inicio) {
                var anda = 0f
                var de = 0L
                val nome = if (inicio) "inicio" else "fim"
                detectHorizontalDragGestures(
                    { anda = 0f; e.pausar(); e.filme.item(i.id)?.let { de = if (inicio) it.inicio else it.fim } }, { e.soltar() }, { e.soltar() },
                ) { m, dx ->
                    m.consume()
                    anda += dx
                    val delta = (anda / us).toLong()
                    // na fila, o começo do clipe não sai do lugar: não há em que encaixar
                    val livre = i is Clipe && inicio
                    val certo = if (livre) delta else gruda(e, i.id, de + delta, (8.dp.toPx() / us).toLong())?.minus(de) ?: delta
                    e.arrastar(acao("aparar", "id" to i.id, "ponta" to nome, "delta" to certo))
                }
            }.semantics { contentDescription = if (inicio) "Aparar o começo" else "Aparar o fim" },
        if (inicio) Alignment.CenterEnd else Alignment.CenterStart,
    ) {
        Box(Modifier.width(14.dp).fillMaxHeight().background(Amarelo, if (inicio) RoundedCornerShape(topStart = 8.dp, bottomStart = 8.dp) else RoundedCornerShape(topEnd = 8.dp, bottomEnd = 8.dp)), Alignment.Center) {
            Box(Modifier.width(2.dp).height(14.dp).background(Color.Black))
        }
    }
}
