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
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.input.InputTransformation
import androidx.compose.foundation.text.input.maxLengthTrim
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.drawText
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.roundToInt
import kotlin.math.sin

private val Fraco = Color(0xFFA3A3A3)
private val CoresMistura = listOf(0xFFE5484D, 0xFFF08C3A, 0xFFF2CF3B, 0xFF5BB65B, 0xFF45C4C4, 0xFF4B7BEC, 0xFF9A63E0, 0xFFE056A8).map { Color(it) }
private val CoresMoldura = listOf(0xFFFFFF, 0xF0E8E2, 0x0C0C0C, 0x8C2F39, 0xD98E4A, 0xE7C65B, 0x5C7A5A, 0x3E6E8E, 0x4A4A78, 0xD7A6B3)

/** O painel do modo Pro: ocupa o espaço que a arrumação da tela der. */
@Composable
fun PainelPro(e: Edicao, pincel: Float, mudarPincel: (Float) -> Unit, apaga: Boolean, mudarApaga: (Boolean) -> Unit, mod: Modifier) = Column(mod) {
    when (e.ferramenta) {
        Ferramenta.Mascaras -> PainelMascaras(e, pincel, mudarPincel, apaga, mudarApaga)
        Ferramenta.Moldura -> PainelMoldura(e)
        Ferramenta.Cortar -> PainelCorte(e)
        else -> PainelRevelar(e)
    }
}

/** Uma fila de escolhas que rola de lado. */
@Composable
private fun Fichas(nomes: List<String>, escolhida: Int, mod: Modifier = Modifier, escolher: (Int) -> Unit) =
    LazyRow(mod.padding(vertical = 6.dp), rememberLazyListState((escolhida - 1).coerceAtLeast(0)), contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        itemsIndexed(nomes) { i, n -> Opcao(n, i == escolhida) { escolher(i) } }
    }

/** Nome, valor e régua; com opções, vira uma fila de botões, e com duas, um liga e desliga. */
@Composable
private fun LinhaControle(e: Edicao, c: Controle, valor: Float, chave: String = c.chave, cor: Color? = null) {
    if (c.opcoes.size == 2 && c.opcoes[0] == "Desligado") {
        val sim = valor > 0.5f
        Row(
            Modifier.fillMaxWidth().height(52.dp).selectable(sim, role = Role.Switch) { e.definir(chave to if (sim) 0f else 1f); e.soltar() }.padding(horizontal = 20.dp),
            Arrangement.SpaceBetween, Alignment.CenterVertically,
        ) {
            Text(c.nome, Modifier.weight(1f), Color.White, fontSize = 15.sp)
            Box(Modifier.width(46.dp).height(26.dp).clip(CircleShape).background(if (sim) Amarelo else Color(0xFF4A4A4A)).padding(3.dp), if (sim) Alignment.CenterEnd else Alignment.CenterStart) {
                Box(Modifier.size(20.dp).clip(CircleShape).background(if (sim) Color.Black else Color.White))
            }
        }
    } else if (c.opcoes.isNotEmpty()) Column(Modifier.padding(top = 8.dp)) {
        Text(c.nome, Modifier.padding(horizontal = 20.dp), Color.White, fontSize = 15.sp)
        Fichas(c.opcoes, valor.roundToInt()) { e.definir(chave to it.toFloat()); e.soltar() }
    } else {
        val texto = if (c.divide == 1f) "${if (c.min < 0 && valor > 0) "+" else ""}${valor.roundToInt()}" else "%.1f".format(valor / c.divide)
        Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            cor?.let { Box(Modifier.size(14.dp).clip(CircleShape).background(it)) }
            Text(c.nome, Modifier.weight(1f), Color.White, fontSize = 15.sp)
            Text(texto, color = if (valor != c.padrao) Color.White else Color(0xFF8A8A8A), fontSize = 15.sp)
        }
        Regua(c.nome, valor, c.min, c.max, c.padrao, { e.definir(chave to it) }, e::soltar)
    }
}

@Composable
private fun Botao(icone: String, nome: String, sim: Boolean = false, f: () -> Unit) = Row(
    Modifier.height(42.dp).clip(RoundedCornerShape(21.dp)).background(if (sim) Color.White else Color(0xFF303030)).clickable(role = Role.Button, onClick = f).padding(start = 12.dp, end = 16.dp),
    Arrangement.spacedBy(6.dp), Alignment.CenterVertically,
) {
    val cor = if (sim) Color.Black else Color.White
    Icone(icone, null, 20.dp, cor)
    Text(nome, color = cor, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1)
}

@Composable
private fun Dica(t: String) = Text(t, Modifier.fillMaxWidth().padding(20.dp, 8.dp), Fraco, fontSize = 14.sp)

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Botoes(conteudo: @Composable () -> Unit) =
    FlowRow(Modifier.fillMaxWidth().padding(16.dp, 6.dp), Arrangement.spacedBy(8.dp), Arrangement.spacedBy(8.dp)) { conteudo() }

private fun LazyListScope.controles(e: Edicao, lista: List<Controle>) = items(lista, { it.chave }) { LinhaControle(e, it, e.estado.valor(it.chave)) }

// ---- revelar ----

@Composable
private fun PainelRevelar(e: Edicao) {
    val (nome, lista) = Catalogo.secoes[e.secao]
    val s = e.estado
    Fichas(Catalogo.secoes.map { it.first }, e.secao) { e.secao = it; e.pedirCinza(false) }
    LazyColumn(Modifier.fillMaxSize().testTag("lista"), contentPadding = PaddingValues(bottom = 16.dp)) {
        when (nome) {
            "Cor" -> {
                item {
                    Botoes {
                        Botao("conta", if (e.contaGotas) "Toque em algo cinza" else "Escolher neutro", e.contaGotas) { e.pedirCinza(!e.contaGotas) }
                        Botao("foto", "Como veio") { e.definir("temperatura" to 0f, "matiz" to 0f); e.soltar() }
                    }
                }
                controles(e, lista)
            }
            "Curva" -> {
                item { Fichas(listOf("Geral", "Vermelho", "Verde", "Azul"), e.canal) { e.canal = it } }
                item { Curva(e, e.canal) }
                item { Dica("Toque na linha para criar um ponto. Dois toques no ponto tiram ele.") }
                controles(e, lista)
            }
            "Misturador" -> {
                item { Fichas(listOf("Matiz", "Saturação", "Luminância"), e.parte) { e.parte = it } }
                val p = "hsl"[e.parte] + "_"
                itemsIndexed(lista.filter { it.chave.startsWith(p) }, { _, c -> c.chave }) { i, c -> LinhaControle(e, c, s.valor(c.chave), cor = CoresMistura[i]) }
            }
            "Gradação" -> {
                item { Fichas(listOf("Sombras", "Meios-tons", "Realces", "Tudo"), e.tom) { e.tom = it } }
                val p = "g" + "smrg"[e.tom] + "_"
                item { Roda(e, p) }
                controles(e, lista.filter { it.chave.startsWith(p) || it.chave == "g_mistura" || it.chave == "g_equilibrio" })
            }
            "Filme" -> {
                controles(e, lista)
                item { Botoes { Botao("sortear", "Sortear poeira, luz e grão") { e.pro("sortear") } } }
            }
            else -> controles(e, lista)
        }
    }
}

/** Interpolação que não passa dos pontos: a mesma ideia da curva do motor, só para desenhar. */
private fun curvaEm(p: List<Offset>, x: Float): Float {
    if (p.isEmpty()) return x
    if (x <= p.first().x) return p.first().y
    if (x >= p.last().x) return p.last().y
    val i = p.indexOfLast { it.x <= x }.coerceAtMost(p.size - 2)
    fun d(k: Int) = (p[k + 1].y - p[k].y) / (p[k + 1].x - p[k].x).coerceAtLeast(1e-4f)
    fun m(k: Int): Float = when (k) {
        0 -> d(0)
        p.size - 1 -> d(k - 1)
        else -> { val (a, b) = d(k - 1) to d(k); if (a * b <= 0) 0f else 2 * a * b / (a + b) }
    }
    val h = (p[i + 1].x - p[i].x).coerceAtLeast(1e-4f)
    val t = (x - p[i].x) / h
    val (t2, t3) = t * t to t * t * t
    return (2 * t3 - 3 * t2 + 1) * p[i].y + (t3 - 2 * t2 + t) * h * m(i) + (-2 * t3 + 3 * t2) * p[i + 1].y + (t3 - t2) * h * m(i + 1)
}

private val EIXO_ESQUERDA = 44.dp
private val EIXO_DIREITA = 14.dp
private val EIXO_TOPO = 8.dp

@Composable
private fun Curva(e: Edicao, canal: Int) {
    val pontos by rememberUpdatedState(e.estado.curvas[canal].ifEmpty { listOf(Offset(0f, 0f), Offset(1f, 1f)) })
    val cor = listOf(Color.White, Color(0xFFFF6B6B), Color(0xFF6BD36B), Color(0xFF6B9BFF))[canal]
    val medidor = rememberTextMeasurer()
    // o tamanho não segue a letra do aparelho: os números precisam caber entre as linhas
    val letra = with(LocalDensity.current) { TextStyle(Color(0xFFB0B0B0), 10.dp.toSp(), lineHeight = 12.dp.toSp()) }
    Box(Modifier.fillMaxWidth().padding(vertical = 6.dp), Alignment.Center) {
        Canvas(
            Modifier.size(216.dp, 200.dp).testTag("curva").semantics { contentDescription = "Curva de tom" }.pointerInput(e, canal) {
                val (esquerda, topo) = EIXO_ESQUERDA.toPx() to EIXO_TOPO.toPx()
                val lado = size.width - esquerda - EIXO_DIREITA.toPx()
                var ultimo = 0L to -1
                fun mandar(p: List<Offset>, vivo: Boolean) = e.pro("curva", "canal" to canal, "pontos" to e.emJson(p), vivo = vivo)
                awaitEachGesture {
                    val d = awaitFirstDown()
                    d.consume()
                    fun aqui(p: Offset) = Offset(((p.x - esquerda) / lado).coerceIn(0f, 1f), (1 - (p.y - topo) / lado).coerceIn(0f, 1f))
                    val q = aqui(d.position)
                    val lista = pontos.toMutableList()
                    var i = lista.indices.minBy { (lista[it] - q).getDistance() }
                    if ((lista[i] - q).getDistance() * lado > 30.dp.toPx()) {
                        // longe de todos: nasce um ponto ali
                        i = lista.indexOfFirst { it.x > q.x }.let { if (it < 0) lista.size else it }
                        lista.add(i, q)
                        mandar(lista, true)
                    } else if (d.uptimeMillis - ultimo.first < 350 && ultimo.second == i && lista.size > 2) {
                        lista.removeAt(i)
                        mandar(lista, false)
                        e.soltar()
                        ultimo = 0L to -1
                        return@awaitEachGesture
                    }
                    ultimo = d.uptimeMillis to i
                    while (true) {
                        val ev = awaitPointerEvent()
                        val c = ev.changes.first()
                        if (c.position != c.previousPosition) {
                            val n = aqui(c.position)
                            val esq = if (i == 0) 0f else lista[i - 1].x + 0.02f
                            val dir = if (i == lista.size - 1) 1f else lista[i + 1].x - 0.02f
                            lista[i] = Offset(n.x.coerceIn(esq, maxOf(esq, dir)), n.y)
                            mandar(lista, true)
                        }
                        ev.changes.forEach { it.consume() }
                        if (ev.changes.none { it.pressed }) break
                    }
                    e.soltar()
                }
            },
        ) {
            val (esquerda, topo) = EIXO_ESQUERDA.toPx() to EIXO_TOPO.toPx()
            val lado = size.width - esquerda - EIXO_DIREITA.toPx()
            val fim = topo + lado
            fun na(p: Offset) = Offset(esquerda + p.x * lado, topo + (1 - p.y) * lado)
            val (faixa, vao) = 4.dp.toPx() to 3.dp.toPx()
            for (k in 0..4) {
                val t = k / 4f
                drawLine(Color(0xFF4A4A4A), na(Offset(t, 0f)), na(Offset(t, 1f)), 1.dp.toPx())
                drawLine(Color(0xFF4A4A4A), na(Offset(0f, t)), na(Offset(1f, t)), 1.dp.toPx())
                val n = medidor.measure("${k * 25}", letra)
                drawText(n, topLeft = Offset(na(Offset(t, 0f)).x - n.size.width / 2, fim + vao * 2 + faixa))
                drawText(n, topLeft = Offset(esquerda - vao * 2 - faixa - n.size.width, na(Offset(0f, t)).y - n.size.height / 2))
            }
            // do escuro ao claro: embaixo o tom que entra, à esquerda o que sai
            drawRect(Brush.horizontalGradient(listOf(Color.Black, cor), esquerda, esquerda + lado), Offset(esquerda, fim + vao), Size(lado, faixa))
            drawRect(Brush.verticalGradient(listOf(cor, Color.Black), topo, fim), Offset(esquerda - vao - faixa, topo), Size(faixa, lado))
            val entra = medidor.measure("Entrada", letra)
            drawText(entra, topLeft = Offset(esquerda + (lado - entra.size.width) / 2, size.height - entra.size.height))
            val sai = medidor.measure("Saída", letra)
            rotate(-90f, Offset(sai.size.height / 2f, topo + lado / 2)) { drawText(sai, topLeft = Offset((sai.size.height - sai.size.width) / 2f, topo + (lado - sai.size.height) / 2)) }
            // sem mudança nenhuma, a curva é esta reta
            drawLine(Color(0xFF8A8A8A), na(Offset(0f, 0f)), na(Offset(1f, 1f)), 1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 4.dp.toPx())))
            val linha = Path()
            for (k in 0..64) na(Offset(k / 64f, curvaEm(pontos, k / 64f).coerceIn(0f, 1f))).let { if (k == 0) linha.moveTo(it.x, it.y) else linha.lineTo(it.x, it.y) }
            drawPath(linha, cor, style = Stroke(2.4.dp.toPx()))
            pontos.forEach { drawCircle(Color.Black, 8.dp.toPx(), na(it)); drawCircle(cor, 6.dp.toPx(), na(it)) }
        }
    }
}

/** A roda de cor: o ângulo é o matiz, a distância do meio é a saturação. */
@Composable
private fun Roda(e: Edicao, p: String) {
    val (h, s) = e.estado.valor("${p}h") to e.estado.valor("${p}s")
    Box(Modifier.fillMaxWidth().padding(vertical = 6.dp), Alignment.Center) {
        Canvas(
            Modifier.size(180.dp).testTag("roda").semantics { contentDescription = "Roda de cor" }.pointerInput(e, p) {
                awaitEachGesture {
                    val d = awaitFirstDown()
                    val r = size.width / 2f - 12.dp.toPx()
                    fun ir(q: Offset) {
                        val (x, y) = q.x - size.width / 2f to q.y - size.height / 2f
                        val sat = (hypot(x, y) / r * 100).coerceAtMost(100f).roundToInt()
                        e.definir("${p}h" to ((atan2(-y, x) * 180 / PI.toFloat() + 360) % 360).coerceAtMost(359f), "${p}s" to if (sat < 4) 0f else sat.toFloat())
                    }
                    d.consume()
                    ir(d.position)
                    while (true) {
                        val ev = awaitPointerEvent()
                        if (ev.changes.first().let { it.position != it.previousPosition }) ir(ev.changes.first().position)
                        ev.changes.forEach { it.consume() }
                        if (ev.changes.none { it.pressed }) break
                    }
                    e.soltar()
                }
            },
        ) {
            val r = size.width / 2 - 12.dp.toPx()
            // a volta de cor corre no sentido contrário ao do relógio
            drawCircle(Brush.sweepGradient((0..12).map { Color.hsv((360 - it * 30f) % 360, 0.85f, 0.95f) }), r)
            drawCircle(Brush.radialGradient(listOf(Color(0xFF9A9A9A), Color(0x009A9A9A)), center, r), r)
            val a = h * PI.toFloat() / 180
            val q = center + Offset(cos(a), -sin(a)) * (s / 100 * r)
            drawCircle(Color.Black, 10.dp.toPx(), q, style = Stroke(4.dp.toPx()))
            drawCircle(Color.White, 10.dp.toPx(), q, style = Stroke(2.4.dp.toPx()))
        }
    }
}

// ---- máscaras ----

@Composable
private fun PainelMascaras(e: Edicao, pincel: Float, mudarPincel: (Float) -> Unit, apaga: Boolean, mudarApaga: (Boolean) -> Unit) {
    val s = e.estado
    var nova by rememberSaveable { mutableStateOf(false) }
    val m = s.aberta
    val escolhendo = nova || s.mascaras.isEmpty()
    LazyRow(Modifier.padding(vertical = 6.dp), contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        item { Botao("mais", "Nova", escolhendo) { nova = !nova } }
        itemsIndexed(s.mascaras) { i, x -> Botao(x.tipo, x.nome, !escolhendo && i == s.mascara) { nova = false; e.pro("mascara_escolher", "i" to i) } }
    }
    LazyColumn(Modifier.fillMaxSize().testTag("lista"), contentPadding = PaddingValues(bottom = 16.dp)) {
        if (escolhendo) {
            item { Dica("Escolha uma parte da foto para mudar só ela.") }
            item { Botoes { for (t in Catalogo.tipos) Botao(t.chave, t.nome) { nova = false; e.novaMascara(t) } } }
            return@LazyColumn
        }
        if (m == null) {
            item { Dica("Toque numa máscara para mexer nela.") }
            return@LazyColumn
        }
        val i = s.mascara
        item {
            Botoes {
                Botao(if (m.visivel) "olho" else "olho_fechado", if (m.visivel) "Esconder" else "Mostrar") { e.pro("mascara_ver", "i" to i) }
                Botao("lixo", "Excluir") { e.pro("mascara_tirar", "i" to i) }
            }
        }
        when (m.tipo) {
            "pincel" -> item {
                Column {
                    Botoes {
                        Botao("pincel", "Pintar", !apaga) { mudarApaga(false) }
                        Botao("apagar", "Borracha", apaga) { mudarApaga(true) }
                    }
                    Row(Modifier.fillMaxWidth().padding(20.dp, 4.dp), Arrangement.SpaceBetween) { Text("Tamanho", color = Color.White, fontSize = 15.sp); Text("${pincel.roundToInt()}", color = Color.White, fontSize = 15.sp) }
                    Regua("Tamanho do pincel", pincel, 6f, 120f, 36f, mudarPincel, {})
                }
            }
            "objeto" -> item { Dica(if (m.cheia) "Para escolher outro, desenhe outra volta na foto." else "Desenhe uma volta em torno do objeto, na foto.") }
            "cor" -> item { Dica("Toque na foto na cor que quer pegar. Cada toque soma uma cor.") }
            "linear" -> item { Dica("Arraste as duas alças na foto: o efeito é cheio na branca e some na outra.") }
            "radial" -> item { Dica("Arraste o centro e as duas pontas na foto.") }
        }
        item { Text("Ver a máscara", Modifier.padding(start = 20.dp, top = 8.dp), Color.White, fontSize = 15.sp) }
        item { Fichas(listOf("Não", "Em vermelho", "Preto e branco", "Só a área"), s.mostrar) { e.pro("mascara_mostrar", "modo" to it) } }
        val forma = Catalogo.tipos.first { it.chave == m.tipo }.forma
        if (m.dona == i) {
            // com a máscara pintada por cima não dá para ver o ajuste
            items(Catalogo.ajustesMascara, { "a_" + it.chave }) { c ->
                val valor = m.valor("a_" + c.chave, c.padrao)
                Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 8.dp), Arrangement.SpaceBetween) {
                    Text(c.nome, color = Color.White, fontSize = 15.sp)
                    Text("${if (c.min < 0 && valor > 0) "+" else ""}${valor.roundToInt()}", color = if (valor != 0f) Color.White else Color(0xFF8A8A8A), fontSize = 15.sp)
                }
                Regua(c.nome, valor, c.min, c.max, c.padrao, { if (e.estado.mostrar > 0) e.pro("mascara_mostrar", "modo" to 0, vivo = true); e.definir("m:a_" + c.chave to it) }, e::soltar)
            }
        } else item { Dica("Os ajustes são os da máscara ${s.mascaras[m.dona].nome}.") }
        items(Catalogo.formaMascara.filter { it.chave in forma && (it.chave != "combinar" || i > 0) && (m.dona == i || it.chave !in listOf("forca", "refinar")) }, { "f_" + it.chave }) { c ->
            LinhaControle(e, c, m.valor(c.chave, c.padrao), "m:" + c.chave)
        }
    }
}

// ---- corte ----

@Composable
private fun PainelCorte(e: Edicao) {
    val s = e.estado
    LazyColumn(Modifier.fillMaxSize().testTag("lista"), contentPadding = PaddingValues(bottom = 16.dp)) {
        item { Fichas(Catalogo.proporcoes, s.proporcao) { e.acao("proporcao", it) } }
        item {
            Botoes {
                Botao("endireitar", "Nivelar sozinho") { e.nivelar() }
                Botao("girar", "Girar") { e.acao("girar") }
                Botao("espelhar", "Espelhar") { e.acao("espelhar") }
                Botao("virar", "Virar", s.valor("espelho_v") > 0) { e.definir("espelho_v" to 1 - s.valor("espelho_v")); e.soltar() }
            }
        }
        item { LinhaControle(e, Controle("angulo", "Endireitar", "", -45f, 45f), s.valor("angulo")) }
        controles(e, Catalogo.controlesPro.filter { it.grupo == "Perspectiva" })
    }
}

// ---- moldura e textos ----

@Composable
private fun Cores(escolhida: Int, escolher: (Int) -> Unit) =
    LazyRow(Modifier.padding(vertical = 8.dp), contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        items(CoresMoldura) { c ->
            val sim = c == escolhida
            Box(
                Modifier.size(42.dp).clip(CircleShape).selectable(sim, role = Role.RadioButton) { escolher(c) }.border(if (sim) 3.dp else 1.dp, if (sim) Amarelo else Color(0xFF5A5A5A), CircleShape)
                    .padding(5.dp).clip(CircleShape).background(Color(0xFF000000 or c.toLong())).semantics { contentDescription = "Cor #%06X".format(c) },
            )
        }
    }

@Composable
private fun PainelMoldura(e: Edicao) {
    val s = e.estado
    var escrever by remember { mutableStateOf<Int?>(null) }
    val t = s.textos.getOrNull(e.texto)
    LazyColumn(Modifier.fillMaxSize().testTag("lista"), contentPadding = PaddingValues(bottom = 16.dp)) {
        item { Text("Modelos", Modifier.padding(start = 20.dp, top = 8.dp), Color.White, fontSize = 15.sp) }
        item { Fichas(Catalogo.modelos, -1) { e.pro("modelo", "i" to it) } }
        for (c in Catalogo.controlesPro.filter { it.grupo == "Moldura" }) {
            if (c.chave == "m_data" && s.data == null) item { Dica("A câmera não anotou a data desta foto.") }
            else item(c.chave) { LinhaControle(e, c, s.valor(c.chave)) }
            if (c.chave == "m_largura" && s.valor("m_tipo").roundToInt() in listOf(3, 7, 8)) item { Cores(s.valor("m_cor").roundToInt()) { e.definir("m_cor" to it.toFloat()); e.soltar() } }
        }
        item { Text("Textos", Modifier.padding(start = 20.dp, top = 8.dp), Color.White, fontSize = 15.sp) }
        item {
            Botoes {
                Botao("mais", "Texto") { escrever = -1 }
                s.textos.forEachIndexed { i, x -> Botao("texto", x.texto.lineSequence().first().take(14), i == e.texto) { e.texto = i } }
            }
        }
        if (t != null) {
            fun mudar(vivo: Boolean = false, x: org.json.JSONObject) { e.pro("texto_mudar", "i" to e.texto, "texto" to x, vivo = vivo); if (!vivo) e.soltar() }
            item {
                Botoes {
                    Botao("lapis", "Escrever") { escrever = e.texto }
                    Botao("lixo", "Excluir texto") { e.pro("texto_tirar", "i" to e.texto); e.texto = -1 }
                }
            }
            item { Dica("Arraste o texto na foto para mudar de lugar.") }
            item {
                val v = t.tamanho * 100
                Row(Modifier.fillMaxWidth().padding(20.dp, 4.dp), Arrangement.SpaceBetween) { Text("Tamanho do texto", color = Color.White, fontSize = 15.sp); Text("${v.roundToInt()}", color = Color.White, fontSize = 15.sp) }
                Regua("Tamanho do texto", v, 1f, 60f, 9f, { mudar(true, t.json(tamanho = it / 100)) }, e::soltar)
            }
            item { Fichas(Catalogo.fontes, t.fonte) { mudar(x = t.json(fonte = it)) } }
            item { Cores(t.cor) { mudar(x = t.json(cor = it)) } }
        }
    }
    escrever?.let { i ->
        Escrever(if (i < 0) "Novo texto" else "Texto", s.textos.getOrNull(i)?.texto ?: "", { escrever = null }) { novo ->
            escrever = null
            if (i < 0) { e.pro("texto_novo", "texto" to novo); e.texto = e.estado.textos.lastIndex }
            else s.textos.getOrNull(i)?.let { e.pro("texto_mudar", "i" to i, "texto" to it.json(texto = novo)); e.soltar() }
        }
    }
}

@Composable
private fun Escrever(titulo: String, antes: String, fechar: () -> Unit, pronto: (String) -> Unit) {
    val campo = rememberTextFieldState(antes)
    val t = campo.text.toString()
    val foco = remember { FocusRequester() }
    Dialog(fechar) {
        LaunchedEffect(Unit) { foco.requestFocus() }
        Column(Modifier.widthIn(max = 420.dp).fillMaxWidth().vidro().padding(22.dp), Arrangement.spacedBy(14.dp)) {
            Text(titulo, color = Color.White, fontSize = 20.sp, fontWeight = FontWeight.SemiBold)
            BasicTextField(
                campo, Modifier.fillMaxWidth().clip(RoundedCornerShape(16.dp)).background(Color(0xFF171717)).padding(16.dp).focusRequester(foco).testTag("escrever"),
                inputTransformation = InputTransformation.maxLengthTrim(200), textStyle = TextStyle(Color.White, 17.sp), cursorBrush = SolidColor(Amarelo),
            )
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceEvenly) {
                Text("Cancelar", Modifier.clip(RoundedCornerShape(20.dp)).clickable(role = Role.Button, onClick = fechar).padding(20.dp, 10.dp), Color.White, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                Text("OK", Modifier.clip(RoundedCornerShape(20.dp)).clickable(t.isNotBlank(), role = Role.Button) { pronto(t.trim()) }.padding(20.dp, 10.dp), if (t.isNotBlank()) Color.White else Color(0xFF6E6E6E), fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
            }
        }
    }
}

// ---- presets ----

/** Os presets da pessoa, vestidos na foto aberta, e o botão de guardar a edição de agora. */
@Composable
fun MeusPresets(e: Edicao, mod: Modifier = Modifier) {
    var guardar by remember { mutableStateOf(false) }
    var tirar by remember { mutableStateOf<String?>(null) }
    var ultimo by rememberSaveable { mutableStateOf("") }
    LazyRow(mod, contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        item { Quadro("Guardar", false, null, { guardar = true }) { Icone("mais", null, 26.dp, Color.White) } }
        itemsIndexed(e.presets, { _, n -> n }) { i, n -> Quadro(n, n == ultimo, e.capasPresets.getOrNull(i), { ultimo = n; e.aplicarPreset(n) }) }
        if (ultimo in e.presets) item { Quadro("Excluir", false, null, { tirar = ultimo }) { Icone("lixo", null, 24.dp, Color.White) } }
    }
    if (guardar) Escrever("Guardar como preset", "", { guardar = false }) { guardar = false; e.guardarPreset(it); ultimo = it.trim() }
    tirar?.let { n ->
        Dialog({ tirar = null }) {
            Column(Modifier.widthIn(max = 420.dp).fillMaxWidth().vidro().padding(22.dp), Arrangement.spacedBy(14.dp)) {
                Text("Excluir o preset $n?", color = Color.White, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                Text("As fotos em que você já usou continuam como estão.", color = Color(0xFFC8C8C8), fontSize = 14.sp)
                Row(Modifier.fillMaxWidth(), Arrangement.SpaceEvenly) {
                    for ((nome, f) in listOf("Cancelar" to {}, "Excluir preset" to { e.tirarPreset(n) }))
                        Text(nome, Modifier.clip(RoundedCornerShape(20.dp)).clickable(role = Role.Button) { tirar = null; f() }.padding(16.dp, 10.dp), Color.White, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }
    }
}

@Composable
private fun Quadro(nome: String, sim: Boolean, img: ImageBitmap?, f: () -> Unit, dentro: @Composable () -> Unit = {}) = Column(Modifier.width(68.dp).clip(RoundedCornerShape(14.dp)).clickable(role = Role.Button, onClick = f), horizontalAlignment = Alignment.CenterHorizontally) {
    val forma = RoundedCornerShape(14.dp)
    Box(
        Modifier.size(64.dp).clip(forma).background(Color(0xFF252525)).then(if (sim) Modifier.border(3.dp, Color.White, forma) else Modifier),
        Alignment.Center,
    ) { img?.let { Image(it, null, Modifier.fillMaxSize().padding(if (sim) 3.dp else 0.dp).clip(forma), contentScale = ContentScale.Crop) }; dentro() }
    Text(nome, Modifier.padding(top = 4.dp), if (sim) Color.White else Fraco, fontSize = 12.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center)
}

/** Histograma ou forma de onda por cima da foto. O toque troca entre os dois e desliga. */
@Composable
fun Escopo(e: Edicao, mod: Modifier) {
    val g = e.grafico
    Box(
        mod.size(132.dp, 52.dp).clip(RoundedCornerShape(12.dp)).background(Color(0xB3101010)).clickable(role = Role.Button) { e.trocarEscopo((e.qualEscopo + 1) % 3) }
            .semantics { contentDescription = listOf("Mostrar histograma", "Histograma", "Forma de onda")[e.qualEscopo] },
        Alignment.Center,
    ) {
        if (g != null && e.qualEscopo > 0) Canvas(Modifier.fillMaxSize().padding(2.dp)) { drawImage(g, dstSize = androidx.compose.ui.unit.IntSize(size.width.toInt(), size.height.toInt())) }
        else Icone("vibracao", null, 22.dp, Color.White)
    }
}
