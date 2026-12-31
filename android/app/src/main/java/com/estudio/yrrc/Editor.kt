// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import android.content.Intent
import android.net.Uri
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed as gridItemsIndexed
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import kotlin.math.abs
import kotlin.math.roundToInt

/** O amarelo que o editor da Galeria usa para o que está escolhido. */
val Amarelo = Color(0xFFFFD43B)

@Composable
fun Editor(m: Modelo, e: Edicao) {
    val s = e.estado
    var controle by rememberSaveable { mutableIntStateOf(0) }
    var endireitar by rememberSaveable { mutableStateOf(false) }
    var modo by rememberSaveable { mutableIntStateOf(0) }
    var pincel by rememberSaveable { mutableFloatStateOf(36f) }
    var salvarComo by rememberSaveable { mutableStateOf(false) }
    var apaga by rememberSaveable { mutableStateOf(false) }
    var meus by rememberSaveable { mutableStateOf(false) }
    val pro = m.pro && e.ferramenta != Ferramenta.Looks && e.ferramenta != Ferramenta.Apagar
    BackHandler { m.voltar() }
    val topo = @Composable { Topo(m, e) { salvarComo = true } }
    val palco = @Composable { mod: Modifier -> Palco(e, modo, pincel, apaga, m.pro, mod) }
    val controles = @Composable {
        if (pro) PainelPro(e, pincel, { pincel = it }, apaga, { apaga = it }, Modifier.widthIn(max = 640.dp).fillMaxSize())
        else Column(Modifier.widthIn(max = 600.dp).fillMaxWidth().height(if (e.ferramenta == Ferramenta.Looks) 184.dp else 168.dp), Arrangement.Center, Alignment.CenterHorizontally) {
            when (e.ferramenta) {
                Ferramenta.Ajustar -> {
                    val c = Catalogo.controles[controle]
                    Rotulo(c.nome, s.valor(c.chave), "")
                    BotoesControle(s, controle) { controle = it }
                    Regua(c.nome, s.valor(c.chave), c.min, 100f, 0f, { e.definir(c.chave, it) }, e::soltar)
                }
                Ferramenta.Looks -> {
                    Row(Modifier.padding(bottom = 8.dp), Arrangement.spacedBy(8.dp)) {
                        Opcao(if (meus || s.look == 0) "Looks" else "${Catalogo.looks[s.look]}  ${s.valor("look_forca").roundToInt()}%", !meus) { meus = false }
                        Opcao("Meus presets", meus) { meus = true }
                    }
                    if (meus) MeusPresets(e, Modifier.height(116.dp)) else TiraLooks(e)
                    if (!meus) if (s.look > 0) Regua("Força do look", s.valor("look_forca"), 0f, 100f, 100f, { e.definir("look_forca", it) }, e::soltar) else Spacer(Modifier.height(44.dp))
                }
                Ferramenta.Cortar -> {
                    Pilula {
                        BotaoPilula("espelhar", "Espelhar", false) { e.acao("espelhar") }
                        BotaoPilula("girar", "Girar", false) { e.acao("girar") }
                        BotaoPilula("proporcao", "Proporção", !endireitar) { endireitar = false }
                        BotaoPilula("endireitar", "Endireitar", endireitar) { endireitar = true }
                    }
                    if (endireitar) {
                        Rotulo("Endireitar", s.valor("angulo"), "°")
                        Regua("Endireitar", s.valor("angulo"), -45f, 45f, 0f, { e.definir("angulo", it) }, e::soltar)
                    } else Proporcoes(s.proporcao) { e.acao("proporcao", it) }
                }
                Ferramenta.Apagar -> {
                    Pilula {
                        BotaoPilula("pincel", "Pincel", modo == 0, true) { modo = 0 }
                        BotaoPilula("contorno", "Contorno", modo == 1, true) { modo = 1 }
                        BotaoPilula("fio", "Linha", modo == 2, true) { modo = 2 }
                    }
                    if (modo == 1) Text("Desenhe uma volta em torno do objeto", Modifier.padding(top = 26.dp, bottom = 22.dp), MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 14.sp)
                    else {
                        Rotulo("Tamanho", pincel, "", sinal = false)
                        Regua("Tamanho do pincel", pincel, 6f, 120f, 36f, { pincel = it }, {})
                    }
                }
                // só existem no modo Pro
                Ferramenta.Mascaras, Ferramenta.Moldura -> Unit
            }
        }
    }
    val segura = WindowInsets.safeDrawing
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val dobra = dobraAtual()
        when (arranjo(maxWidth, maxHeight, dobra)) {
            Arranjo.EM_PE -> Column(Modifier.fillMaxSize().windowInsetsPadding(segura), horizontalAlignment = Alignment.CenterHorizontally) {
                topo()
                palco(Modifier.weight(1f).fillMaxWidth())
                if (pro) Box(Modifier.fillMaxWidth().weight(0.72f), Alignment.TopCenter) { controles() } else controles()
                Ferramentas(e, false, m.pro)
            }
            Arranjo.DEITADO -> Row(Modifier.fillMaxSize().windowInsetsPadding(segura)) {
                palco(Modifier.weight(1f).fillMaxHeight())
                Column(Modifier.width(336.dp).fillMaxHeight()) {
                    topo()
                    Box(Modifier.weight(1f).fillMaxWidth(), Alignment.Center) { controles() }
                }
                Ferramentas(e, true, m.pro)
            }
            Arranjo.TABLET -> Row(Modifier.fillMaxSize().windowInsetsPadding(segura)) {
                palco(Modifier.weight(1f).fillMaxHeight())
                Column(Modifier.width(380.dp).fillMaxHeight(), horizontalAlignment = Alignment.CenterHorizontally) {
                    topo()
                    Box(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 12.dp).clip(RoundedCornerShape(26.dp)).background(Color(0xFF171717))) {
                        if (pro) controles() else when (e.ferramenta) {
                            Ferramenta.Ajustar -> ListaControles(e)
                            Ferramenta.Looks -> GradeLooks(e)
                            else -> Box(Modifier.fillMaxWidth().padding(vertical = 16.dp)) { controles() }
                        }
                    }
                    Ferramentas(e, false, m.pro)
                }
            }
            Arranjo.LIVRO -> Row(Modifier.fillMaxSize()) {
                palco(Modifier.width(dobra!!.inicio).fillMaxHeight().windowInsetsPadding(segura.only(WindowInsetsSides.Vertical + WindowInsetsSides.Left)))
                Spacer(Modifier.width(dobra.fim - dobra.inicio))
                Column(Modifier.weight(1f).fillMaxHeight().windowInsetsPadding(segura.only(WindowInsetsSides.Vertical + WindowInsetsSides.Right)), horizontalAlignment = Alignment.CenterHorizontally) {
                    topo()
                    Box(Modifier.weight(1f).fillMaxWidth(), Alignment.Center) { controles() }
                    Ferramentas(e, false, m.pro)
                }
            }
            Arranjo.MESA -> Column(Modifier.fillMaxSize(), horizontalAlignment = Alignment.CenterHorizontally) {
                palco(Modifier.height(dobra!!.inicio).fillMaxWidth().windowInsetsPadding(segura.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top)))
                Spacer(Modifier.height(dobra.fim - dobra.inicio))
                Column(Modifier.weight(1f).windowInsetsPadding(segura.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)), horizontalAlignment = Alignment.CenterHorizontally) {
                    topo()
                    Box(Modifier.weight(1f).fillMaxWidth(), Alignment.Center) { controles() }
                    Ferramentas(e, false, m.pro)
                }
            }
        }
    }
    if (salvarComo) SalvarComo(m, e) { salvarComo = false }
}

@Composable
private fun Ferramentas(e: Edicao, dePe: Boolean, pro: Boolean) {
    val botoes = @Composable {
        val simples = listOf(
            Triple(Ferramenta.Cortar, "cortar", "Cortar"), Triple(Ferramenta.Looks, "looks", "Looks"),
            Triple(Ferramenta.Ajustar, "dial", "Ajustar"), Triple(Ferramenta.Apagar, "apagar", "Apagar objeto"),
        )
        for ((f, icone, nome) in if (pro) simples + listOf(Triple(Ferramenta.Mascaras, "mascara", "Máscaras"), Triple(Ferramenta.Moldura, "moldura", "Moldura")) else simples) {
            val sim = e.ferramenta == f
            Box(Modifier.size(if (pro) 48.dp else 56.dp).clip(CircleShape).selectable(sim, role = Role.Tab) { e.trocar(f) }, Alignment.Center) { Icone(icone, nome, 28.dp, if (sim) Amarelo else Color.White) }
        }
    }
    if (dePe) Column(Modifier.fillMaxHeight().padding(horizontal = 6.dp), Arrangement.SpaceEvenly) { botoes() }
    else Row(Modifier.widthIn(max = 480.dp).fillMaxWidth().padding(12.dp, 6.dp), Arrangement.SpaceEvenly) { botoes() }
}

/** No tablet deitado cabe tudo: cada controle com a sua régua, separados por grupo. */
@Composable
private fun ListaControles(e: Edicao) = LazyColumn(contentPadding = PaddingValues(vertical = 8.dp)) {
    for ((grupo, lista) in Catalogo.controles.groupBy { it.grupo }) {
        item(grupo) { Text(grupo, Modifier.padding(20.dp, 14.dp, 20.dp, 4.dp).semantics { heading() }, Color(0xFFA3A3A3), fontSize = 14.sp, fontWeight = FontWeight.Medium) }
        items(lista, { it.chave }) { c ->
            val v = e.estado.valor(c.chave).roundToInt()
            Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 20.dp, top = 8.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Icone(c.chave, null, 22.dp, if (v != 0) Amarelo else Color.White)
                Text(c.nome, Modifier.weight(1f), Color.White, fontSize = 15.sp)
                Text(if (v > 0) "+$v" else "$v", color = if (v != 0) Color.White else Color(0xFF8A8A8A), fontSize = 15.sp)
            }
            Regua(c.nome, e.estado.valor(c.chave), c.min, 100f, 0f, { e.definir(c.chave, it) }, e::soltar)
        }
    }
}

@Composable
private fun GradeLooks(e: Edicao) = Column {
    val s = e.estado
    Text("Meus presets", Modifier.padding(20.dp, 14.dp, 20.dp, 8.dp).semantics { heading() }, Color(0xFFA3A3A3), fontSize = 14.sp, fontWeight = FontWeight.Medium)
    MeusPresets(e)
    LazyVerticalGrid(GridCells.Fixed(3), Modifier.weight(1f), contentPadding = PaddingValues(16.dp), horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        gridItemsIndexed(Catalogo.looks) { i, nome ->
            Column(horizontalAlignment = Alignment.CenterHorizontally) {
                MiniaturaLook(e, i, nome, Modifier.fillMaxWidth().aspectRatio(1f))
                Text(nome, Modifier.padding(top = 4.dp).clearAndSetSemantics {}, if (s.look == i) Color.White else Color(0xFFA3A3A3), fontSize = 13.sp, maxLines = 1)
            }
        }
    }
    if (s.look > 0) Column(Modifier.fillMaxWidth().padding(bottom = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Rotulo(Catalogo.looks[s.look], s.valor("look_forca"), "%")
        Regua("Força do look", s.valor("look_forca"), 0f, 100f, 100f, { e.definir("look_forca", it) }, e::soltar)
    }
}

@Composable
private fun Topo(m: Modelo, e: Edicao, salvarComo: () -> Unit) {
    val s = e.estado
    val ctx = LocalContext.current
    var menu by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth().height(60.dp).padding(start = 8.dp, end = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Toque("desfazer", "Desfazer", s.desfaz) { e.acao("desfazer") }
        Toque("refazer", "Refazer", s.refaz) { e.acao("refazer") }
        Box(
            Modifier.padding(start = 4.dp).height(32.dp).clip(CircleShape).background(if (m.pro) Amarelo else Color(0xFF303030)).selectable(m.pro, role = Role.Switch) { m.trocarPro() }
                .semantics { contentDescription = "Modo Pro" }.padding(horizontal = 12.dp),
            Alignment.Center,
        ) { Text("Pro", Modifier.clearAndSetSemantics {}, if (m.pro) Color.Black else Color.White, fontSize = 14.sp, fontWeight = FontWeight.Bold) }
        Spacer(Modifier.weight(1f))
        for ((nome, f) in listOf("Reverter" to { e.acao("reverter") }, "Salvar" to { m.salvar() })) {
            Text(
                nome, Modifier.clip(RoundedCornerShape(20.dp)).clickable(s.mudou, role = Role.Button, onClick = f).padding(7.dp, 8.dp),
                if (s.mudou) Color.White else Color(0xFF6E6E6E), fontSize = 17.sp, fontWeight = FontWeight.SemiBold, maxLines = 1,
            )
        }
        Box {
            Toque("pontos", "Mais opções", true) { menu = true }
            MenuVidro(menu, { menu = false }) {
                ItemVidro("Salvar como…") { menu = false; salvarComo() }
                Pontilhado()
                ItemVidro("Salvar e compartilhar") {
                    menu = false
                    m.salvar { uri: Uri ->
                        val i = Intent(Intent.ACTION_SEND).setType("image/jpeg").putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                        ctx.startActivity(Intent.createChooser(i, null))
                    }
                }
            }
        }
    }
}

@Composable
fun Toque(icone: String, nome: String, ligado: Boolean, f: () -> Unit) =
    Box(Modifier.size(48.dp).clip(CircleShape).clickable(ligado, role = Role.Button, onClick = f), Alignment.Center) { Icone(icone, nome, 26.dp, if (ligado) Color.White else Color(0xFF6E6E6E)) }

@Composable
fun Rotulo(nome: String, valor: Float?, unidade: String, sinal: Boolean = true) {
    val v = valor?.roundToInt()
    val t = if (v == null || (v == 0 && sinal)) nome else "$nome  ${if (v > 0 && sinal && unidade != "%") "+" else ""}$v$unidade"
    Text(t, Modifier.padding(vertical = 4.dp), Color.White, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1)
}

@Composable
private fun BotoesControle(s: Estado, escolhido: Int, escolher: (Int) -> Unit) {
    val lista = rememberLazyListState()
    // o escolhido fica no meio da tela, como na Galeria
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val lado = 60.dp
        val margem = ((maxWidth - lado) / 2).coerceAtLeast(12.dp)
        LaunchedEffect(escolhido) { lista.animateScrollToItem(escolhido) }
        LazyRow(state = lista, contentPadding = PaddingValues(horizontal = margem), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            itemsIndexed(Catalogo.controles) { i, c ->
                val sim = i == escolhido
                val mexido = s.valor(c.chave) != 0f
                Box(
                    Modifier.size(lado).clip(CircleShape).background(if (sim) Color.White else Color(0xFF252525))
                        .then(if (mexido && !sim) Modifier.border(2.dp, Amarelo, CircleShape) else Modifier).selectable(sim, role = Role.Tab) { escolher(i) },
                    Alignment.Center,
                ) { Icone(c.chave, c.nome, 26.dp, if (sim) Color.Black else Color.White) }
            }
        }
    }
}

/** Régua da Galeria: a marca amarela fica parada e a escala corre embaixo do dedo. Dois toques voltam ao valor de fábrica. */
@Composable
fun Regua(nome: String, valor: Float, min: Float, max: Float, padrao: Float, mudar: (Float) -> Unit, soltar: () -> Unit) {
    val agora by rememberUpdatedState(valor)
    val muda by rememberUpdatedState(mudar)
    val solta by rememberUpdatedState(soltar)
    val toque = LocalHapticFeedback.current
    // réguas compridas andam mais depressa, e as curtas mais devagar
    val porUnidade = if (max - min > 250) 1.5.dp else if (max - min <= 40) 8.dp else 4.dp
    Canvas(
        Modifier.fillMaxWidth().height(44.dp)
            .semantics {
                contentDescription = nome
                progressBarRangeInfo = ProgressBarRangeInfo(valor, min..max)
                setProgress { muda(it.coerceIn(min, max)); solta(); true }
            }
            .pointerInput(nome, min, max) { detectTapGestures(onDoubleTap = { muda(padrao); solta() }) }
            .pointerInput(nome, min, max) {
                var v = 0f
                detectHorizontalDragGestures({ v = agora }, { solta() }, { solta() }) { c, dx ->
                    c.consume()
                    val antes = v.roundToInt()
                    v = (v - dx / porUnidade.toPx()).coerceIn(min, max)
                    val novo = v.roundToInt()
                    if (novo != antes) {
                        if (novo == padrao.roundToInt()) toque.performHapticFeedback(HapticFeedbackType.SegmentTick)
                        muda(novo.toFloat())
                    }
                }
            },
    ) {
        val passo = porUnidade.toPx()
        val pulo = if (max - min > 250) 5 else if (max - min <= 40) 1 else 2
        val meio = size.width / 2
        val alcance = minOf(meio, 170.dp.toPx())
        val base = size.height - 12.dp.toPx()
        var t = (min / pulo).toInt() * pulo
        while (t <= max) {
            val x = meio + (t - valor) * passo
            val longe = abs(x - meio) / alcance
            if (longe < 1f) {
                val forte = t % (pulo * 5) == 0
                drawLine(Color.White.copy(alpha = (if (forte) 0.95f else 0.45f) * (1f - longe * longe)), Offset(x, base), Offset(x, base - 9.dp.toPx()), 1.4.dp.toPx())
                if (t == padrao.roundToInt()) drawCircle(Color.White.copy(alpha = 1f - longe), 2.dp.toPx(), Offset(x, base + 7.dp.toPx()))
            }
            t += pulo
        }
        drawLine(Amarelo, Offset(meio, base), Offset(meio, base - 22.dp.toPx()), 2.4.dp.toPx(), StrokeCap.Round)
    }
}

@Composable
private fun TiraLooks(e: Edicao) = LazyRow(contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
    itemsIndexed(Catalogo.looks) { i, nome -> MiniaturaLook(e, i, nome, Modifier.size(64.dp)) }
}

@Composable
private fun MiniaturaLook(e: Edicao, i: Int, nome: String, mod: Modifier) {
    val sim = e.estado.look == i
    val forma = RoundedCornerShape(14.dp)
    Box(
        mod.clip(forma).background(Color(0xFF252525)).then(if (sim) Modifier.border(3.dp, Color.White, forma) else Modifier)
            .selectable(sim, role = Role.Tab) { e.acao("look", i) }.semantics { contentDescription = nome },
    ) { e.looks.getOrNull(i)?.let { Image(it, null, Modifier.fillMaxSize().padding(if (sim) 3.dp else 0.dp).clip(RoundedCornerShape(if (sim) 11.dp else 14.dp)), contentScale = ContentScale.Crop) } }
}

@Composable
fun Pilula(conteudo: @Composable () -> Unit) = Row(
    Modifier.clip(RoundedCornerShape(30.dp)).background(Color(0xFF1A1A1A)).border(1.dp, Color(0xFF3B3B3B), RoundedCornerShape(30.dp)).padding(6.dp),
    Arrangement.spacedBy(4.dp),
) { conteudo() }

@Composable
fun BotaoPilula(icone: String, nome: String, sim: Boolean, comNome: Boolean = false, f: () -> Unit) = Row(
    Modifier.height(48.dp).clip(RoundedCornerShape(24.dp)).background(if (sim) Color(0xFF3B3B3B) else Color.Transparent).clickable(role = Role.Button, onClick = f)
        .padding(horizontal = if (comNome) 11.dp else 16.dp),
    Arrangement.spacedBy(6.dp), Alignment.CenterVertically,
) {
    Icone(icone, if (comNome) null else nome, 24.dp, if (sim) Amarelo else Color.White)
    if (comNome) Text(nome, color = Color.White, fontSize = 14.sp, maxLines = 1)
}

@Composable
fun Opcao(nome: String, sim: Boolean, mod: Modifier = Modifier, f: () -> Unit) = Box(
    mod.height(42.dp).clip(RoundedCornerShape(21.dp)).background(if (sim) Color.White else Color(0xFF303030)).selectable(sim, role = Role.RadioButton, onClick = f).padding(horizontal = 18.dp),
    Alignment.Center,
) { Text(nome, color = if (sim) Color.Black else Color.White, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1) }

@Composable
private fun Proporcoes(escolhida: Int, escolher: (Int) -> Unit) = LazyRow(
    Modifier.padding(top = 18.dp, bottom = 12.dp), contentPadding = PaddingValues(horizontal = 16.dp), horizontalArrangement = Arrangement.spacedBy(8.dp),
) { itemsIndexed(Catalogo.proporcoes) { i, nome -> Opcao(nome, i == escolhida) { escolher(i) } } }

@Composable
private fun SalvarComo(m: Modelo, e: Edicao, fechar: () -> Unit) {
    var png by rememberSaveable { mutableStateOf(false) }
    var lado by rememberSaveable { mutableIntStateOf(0) }
    var qualidade by rememberSaveable { mutableFloatStateOf(95f) }
    val s = e.estado
    Dialog(fechar) {
        Column(Modifier.widthIn(max = 420.dp).fillMaxWidth().vidro().verticalScroll(rememberScrollState()).padding(22.dp), Arrangement.spacedBy(10.dp)) {
            Text("Salvar como", color = Color.White, fontSize = 20.sp, fontWeight = FontWeight.SemiBold)
            Text("Formato", color = Color(0xFFC8C8C8), fontSize = 14.sp)
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Opcao("JPEG", !png, Modifier.weight(1f)) { png = false }
                Opcao("PNG", png, Modifier.weight(1f)) { png = true }
            }
            Text("Tamanho", color = Color(0xFFC8C8C8), fontSize = 14.sp)
            for (linha in listOf(listOf("Original" to 0, "4096 px" to 4096), listOf("2048 px" to 2048, "1080 px" to 1080))) {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { for ((nome, l) in linha) Opcao(nome, lado == l, Modifier.weight(1f)) { lado = l } }
            }
            val k = if (lado == 0) 1f else minOf(1f, lado.toFloat() / maxOf(s.largura, s.altura))
            Text("${(s.largura * k).roundToInt()} × ${(s.altura * k).roundToInt()} pixels", color = Color(0xFFC8C8C8), fontSize = 14.sp)
            if (!png) {
                Text("Qualidade ${qualidade.roundToInt()}%", color = Color.White, fontSize = 14.sp)
                Regua("Qualidade", qualidade, 40f, 100f, 95f, { qualidade = it }, {})
            }
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceEvenly) {
                for ((nome, f) in listOf("Cancelar" to fechar, "Salvar" to { fechar(); m.salvar(png, qualidade.roundToInt(), lado) }))
                    Text(nome, Modifier.clip(RoundedCornerShape(20.dp)).clickable(role = Role.Button, onClick = f).padding(20.dp, 10.dp), Color.White, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
            }
        }
    }
}
