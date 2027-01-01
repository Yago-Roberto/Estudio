// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import android.content.Intent
import android.view.SurfaceView
import android.view.WindowManager
import androidx.activity.compose.BackHandler
import androidx.activity.compose.LocalActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.activity.result.contract.ActivityResultContracts.PickMultipleVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import kotlin.math.abs
import kotlin.math.roundToInt

private enum class Painel { NENHUM, VELOCIDADE, VOLUME, SUAVIZAR, COR, LOOKS, PASSAGEM, ESCREVER, LETRA, TINTA, FORMATO }

private val TINTAS = listOf(0xFFFFFF, 0x000000, 0xFFD60A, 0xFF453A, 0x30D158, 0x64A0FF, 0xFF78C8)

@Composable
fun EditorVideo(m: Modelo, e: EdicaoVideo) {
    val f = e.filme
    var painel by rememberSaveable { mutableStateOf(Painel.NENHUM) }
    var cheia by rememberSaveable { mutableStateOf(false) }
    var exportar by rememberSaveable { mutableStateOf(false) }
    val clipes = rememberLauncherForActivityResult(PickMultipleVisualMedia()) { if (it.isNotEmpty()) m.acrescentar(it) }
    val sons = rememberLauncherForActivityResult(OpenDocument()) { if (it != null) m.acrescentar(listOf(it), true) }
    val mais = { clipes.launch(PickVisualMediaRequest(PickVisualMedia.ImageAndVideo)) }
    // outro item escolhido: o painel aberto pode não valer para ele
    LaunchedEffect(e.escolhido) { if (painel != Painel.ESCREVER || e.item !is Texto) painel = Painel.NENHUM }
    BackHandler { if (cheia) cheia = false else if (painel != Painel.NENHUM) painel = Painel.NENHUM else if (e.escolhido != 0L) e.escolher(0) else m.voltar() }
    TelaAcesa(e.tocando || e.progresso >= 0)

    val topo = @Composable { Topo(m, e) { exportar = true } }
    val palco = @Composable { mod: Modifier -> PalcoVideo(e, mod) }
    val comandos = @Composable { Comandos(e, cheia) { cheia = !cheia } }
    val linha = @Composable { mod: Modifier -> LinhaTempo(e, mais, mod) }
    val ferramentas = @Composable { Ferramentas(m, e, { painel = it }) { sons.launch(arrayOf("audio/*", "video/*")) } }
    val aberto = @Composable { mod: Modifier -> Aberto(e, painel, mod) { painel = Painel.NENHUM } }
    val segura = WindowInsets.safeDrawing
    val temPainel = painel != Painel.NENHUM

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val dobra = dobraAtual()
        if (cheia) Column(Modifier.fillMaxSize().background(Color.Black).windowInsetsPadding(segura)) {
            palco(Modifier.weight(1f).fillMaxWidth())
            comandos()
        } else when (arranjo(maxWidth, maxHeight, dobra)) {
            Arranjo.EM_PE -> Column(Modifier.fillMaxSize().windowInsetsPadding(segura)) {
                topo()
                palco(Modifier.weight(1f).fillMaxWidth())
                comandos()
                linha(Modifier.fillMaxWidth().height(if (this@BoxWithConstraints.maxHeight < 700.dp) 130.dp else 190.dp))
                if (temPainel) aberto(Modifier.fillMaxWidth()) else ferramentas()
            }
            // tela baixa: o painel toma o lugar da linha do tempo
            Arranjo.DEITADO -> Column(Modifier.fillMaxSize().windowInsetsPadding(segura)) {
                Row(Modifier.weight(1f).fillMaxWidth()) {
                    palco(Modifier.weight(1f).fillMaxHeight())
                    Column(Modifier.width(336.dp).fillMaxHeight()) {
                        topo()
                        Box(Modifier.weight(1f).fillMaxWidth(), Alignment.Center) { if (temPainel) aberto(Modifier.fillMaxWidth()) else ferramentas() }
                        comandos()
                    }
                }
                linha(Modifier.fillMaxWidth().height(120.dp))
            }
            Arranjo.TABLET -> Column(Modifier.fillMaxSize().windowInsetsPadding(segura)) {
                Row(Modifier.weight(1f).fillMaxWidth()) {
                    Column(Modifier.weight(1f).fillMaxHeight()) {
                        palco(Modifier.weight(1f).fillMaxWidth())
                        comandos()
                    }
                    Column(Modifier.width(380.dp).fillMaxHeight()) {
                        topo()
                        Box(Modifier.weight(1f).fillMaxWidth().padding(12.dp, 0.dp, 12.dp, 10.dp).clip(RoundedCornerShape(26.dp)).background(Color(0xFF171717))) {
                            if (temPainel) aberto(Modifier.fillMaxSize()) else Text(
                                if (e.item == null) "Toque num item da linha do tempo para editar" else e.item.let { if (it is Clipe) it.nome else if (it is Som) it.nome else "Texto" },
                                Modifier.align(Alignment.Center).padding(24.dp), Color(0xFFA3A3A3), fontSize = 15.sp,
                            )
                        }
                    }
                }
                linha(Modifier.fillMaxWidth().height(190.dp))
                ferramentas()
            }
            Arranjo.LIVRO -> Row(Modifier.fillMaxSize()) {
                Column(Modifier.width(dobra!!.inicio).fillMaxHeight().windowInsetsPadding(segura.only(WindowInsetsSides.Vertical + WindowInsetsSides.Left))) {
                    palco(Modifier.weight(1f).fillMaxWidth())
                    comandos()
                }
                Spacer(Modifier.width(dobra.fim - dobra.inicio))
                Column(Modifier.weight(1f).fillMaxHeight().windowInsetsPadding(segura.only(WindowInsetsSides.Vertical + WindowInsetsSides.Right))) {
                    topo()
                    linha(Modifier.weight(1f).fillMaxWidth())
                    if (temPainel) aberto(Modifier.fillMaxWidth()) else ferramentas()
                }
            }
            Arranjo.MESA -> Column(Modifier.fillMaxSize()) {
                palco(Modifier.height(dobra!!.inicio).fillMaxWidth().windowInsetsPadding(segura.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top)))
                Spacer(Modifier.height(dobra.fim - dobra.inicio))
                Column(Modifier.weight(1f).windowInsetsPadding(segura.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom))) {
                    topo()
                    comandos()
                    // metade da tela é pouco para os dois: o painel fica no lugar da linha
                    if (temPainel) aberto(Modifier.weight(1f).fillMaxWidth()) else {
                        linha(Modifier.weight(1f).fillMaxWidth())
                        ferramentas()
                    }
                }
            }
        }
    }
    if (exportar || e.progresso >= 0) Exportar(e) { exportar = false }
}

/** A tela não apaga enquanto o vídeo toca ou é exportado. */
@Composable
fun TelaAcesa(sim: Boolean) {
    val w = LocalActivity.current?.window
    DisposableEffect(sim) {
        if (sim) w?.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        onDispose { w?.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) }
    }
}

@Composable
private fun Topo(m: Modelo, e: EdicaoVideo, exportar: () -> Unit) = Row(Modifier.fillMaxWidth().height(60.dp).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
    Toque("voltar", "Voltar", true) { m.voltar() }
    Text(e.nome, Modifier.weight(1f).padding(horizontal = 6.dp), Color(0xFFA3A3A3), fontSize = 15.sp, maxLines = 1, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
    val pode = e.filme.clipes.isNotEmpty()
    Row(
        Modifier.height(44.dp).clip(RoundedCornerShape(22.dp)).background(Color(0xFF252525)).clickable(pode, role = Role.Button) { e.pausar(); exportar() }.padding(horizontal = 16.dp),
        Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
    ) {
        val cor = if (pode) Color.White else Color(0xFF6E6E6E)
        Icone("exportar", null, 20.dp, cor)
        Text("Exportar", color = cor, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
private fun Comandos(e: EdicaoVideo, cheia: Boolean, tela: () -> Unit) = Box(Modifier.fillMaxWidth().height(52.dp).padding(horizontal = 8.dp)) {
    if (!cheia) Row(Modifier.align(Alignment.CenterStart)) {
        Toque("desfazer", "Desfazer", e.filme.desfaz) { e.desfazer() }
        Toque("refazer", "Refazer", e.filme.refaz) { e.refazer() }
    }
    Row(Modifier.align(Alignment.Center), verticalAlignment = Alignment.CenterVertically) {
        Toque(if (e.tocando) "pausar" else "tocar", if (e.tocando) "Pausar" else "Tocar", e.filme.clipes.isNotEmpty()) { if (e.tocando) e.pausar() else e.tocar() }
        Text(tempo(e.pos), color = Color.White, fontSize = 14.sp, fontWeight = FontWeight.Medium)
        Text(" / ${tempo(e.filme.duracao)}", color = Color(0xFFA3A3A3), fontSize = 14.sp)
    }
    Box(Modifier.align(Alignment.CenterEnd)) { Toque(if (cheia) "fechar" else "encher", if (cheia) "Sair da tela cheia" else "Tela cheia", true, tela) }
}

@Composable
private fun PalcoVideo(e: EdicaoVideo, mod: Modifier) = BoxWithConstraints(mod.testTag("palco").background(Color(0xFF0C0C0C)), Alignment.Center) {
    val f = e.filme
    val largo = maxWidth / maxHeight > f.aspecto
    Box(Modifier.then(if (largo) Modifier.fillMaxHeight() else Modifier.fillMaxWidth()).aspectRatio(f.aspecto, largo)) {
        AndroidView({ SurfaceView(it).also(e::mostrarEm) }, Modifier.fillMaxSize(), onRelease = e::largar)
        e.amostra?.let { a ->
            val c = e.item as? Clipe
            Image(a, null, Modifier.fillMaxSize().background(Color.Black), contentScale = if (c?.preencher == true) ContentScale.Crop else ContentScale.Fit)
        }
        Box(Modifier.fillMaxSize().pointerInput(e) { detectTapGestures { if (e.tocando) e.pausar() else e.tocar() } })
        val t = e.item as? Texto
        if (t != null && e.pos in t.inicio..t.fim) MolduraTexto(e, t)
    }
    if (f.clipes.isEmpty()) Text("Toque no + para pôr vídeos e fotos", color = Color(0xFFA3A3A3), fontSize = 15.sp)
}

/** A moldura do texto escolhido. Arrastar leva o texto; perto do meio ele se encaixa. */
@Composable
private fun MolduraTexto(e: EdicaoVideo, t: Texto) = BoxWithConstraints(Modifier.fillMaxSize()) {
    val alto = minOf(maxWidth, maxHeight) * t.tamanho / 100f
    val linhas = t.texto.lines()
    val w = alto * 0.62f * linhas.maxOf { it.length }.coerceAtLeast(2) + 24.dp
    val h = alto * 1.2f * linhas.size + 20.dp
    Box(
        Modifier.align(Alignment.TopStart).offset { IntOffset((maxWidth * t.x - w / 2).roundToPx(), (maxHeight * t.y - h / 2).roundToPx()) }
            .size(w, h).border(1.5.dp, Amarelo, RoundedCornerShape(10.dp))
            .pointerInput(t.id) {
                var x = 0f
                var y = 0f
                val (tw, th) = maxWidth.toPx() to maxHeight.toPx()
                fun encaixa(v: Float) = if (abs(v - 0.5f) < 0.02f) 0.5f else v
                detectDragGestures({ e.pausar(); (e.filme.item(t.id) as? Texto)?.let { x = it.x; y = it.y } }, { e.soltar() }, { e.soltar() }) { c, d ->
                    c.consume()
                    x = (x + d.x / tw).coerceIn(0f, 1f)
                    y = (y + d.y / th).coerceIn(0f, 1f)
                    e.arrastar(acao("posicionar", "id" to t.id, "x" to encaixa(x).toDouble(), "y" to encaixa(y).toDouble()), true)
                }
            }.semantics { contentDescription = "Lugar do texto" },
    )
}

// ---- ferramentas ----

@Composable
private fun Ferramentas(m: Modelo, e: EdicaoVideo, abrir: (Painel) -> Unit, som: () -> Unit) {
    val i = e.item
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(8.dp, 4.dp), Arrangement.spacedBy(2.dp, Alignment.CenterHorizontally)) {
        BotaoFerramenta("tesoura", "Dividir", e.filme.duracao > 0) { e.dividir() }
        when (i) {
            null -> {
                BotaoFerramenta("texto", "Texto") {
                    e.fazer(acao("acrescentar_texto", "texto" to org.json.JSONObject().put("texto", "Texto").put("inicio", e.pos.coerceAtMost((e.filme.duracao - SEGUNDO).coerceAtLeast(0)))))
                    abrir(Painel.ESCREVER)
                }
                BotaoFerramenta("musica", "Som", f = som)
                BotaoFerramenta("proporcao", "Formato") { abrir(Painel.FORMATO) }
            }
            is Clipe -> {
                if (!i.foto) BotaoFerramenta("velocidade", "Velocidade") { abrir(Painel.VELOCIDADE) }
                if (i.temSom) BotaoFerramenta("volume", "Volume") { abrir(Painel.VOLUME) }
                BotaoFerramenta("dial", "Cor") { abrir(Painel.COR) }
                BotaoFerramenta("looks", "Looks") { abrir(Painel.LOOKS) }
                if (i.inicio > 0) BotaoFerramenta("passagem", "Passagem") { abrir(Painel.PASSAGEM) }
                BotaoFerramenta("encher", if (i.preencher) "Caber" else "Encher") { e.fazer(acao("preencher", "id" to i.id, "valor" to !i.preencher)) }
                BotaoFerramenta("girar", "Girar") { e.fazer(acao("girar", "id" to i.id)) }
                if (i.temSom && !i.mudo) BotaoFerramenta("musica", "Separar som") { e.fazer(acao("separar_som", "id" to i.id)) }
            }
            is Som -> {
                BotaoFerramenta("volume", "Volume") { abrir(Painel.VOLUME) }
                BotaoFerramenta("suavizar", "Suavizar") { abrir(Painel.SUAVIZAR) }
                BotaoFerramenta("velocidade", "Velocidade") { abrir(Painel.VELOCIDADE) }
                BotaoFerramenta("onda", "Editar no áudio") { m.levarAoAudio(i) }
            }
            is Texto -> {
                BotaoFerramenta("lapis", "Escrever") { abrir(Painel.ESCREVER) }
                BotaoFerramenta("letra", "Tamanho") { abrir(Painel.LETRA) }
                BotaoFerramenta("cor", "Cor") { abrir(Painel.TINTA) }
            }
        }
        if (i != null) {
            BotaoFerramenta("duplicar", "Duplicar") { e.fazer(acao("duplicar", "id" to i.id)) }
            BotaoFerramenta("lixo", "Apagar") { e.fazer(acao("tirar", "id" to i.id)) }
        }
    }
}

@Composable
fun BotaoFerramenta(icone: String, nome: String, ligado: Boolean = true, f: () -> Unit) = Column(
    Modifier.widthIn(min = 68.dp).height(60.dp).clip(RoundedCornerShape(18.dp)).clickable(ligado, role = Role.Button, onClick = f).padding(horizontal = 6.dp),
    Arrangement.spacedBy(4.dp, Alignment.CenterVertically), Alignment.CenterHorizontally,
) {
    val cor = if (ligado) Color.White else Color(0xFF6E6E6E)
    Icone(icone, null, 25.dp, cor)
    Text(nome, color = cor, fontSize = 12.sp, maxLines = 1)
}

@Composable
private fun Aberto(e: EdicaoVideo, p: Painel, mod: Modifier, fechar: () -> Unit) = Column(mod.verticalScroll(rememberScrollState()).padding(bottom = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
    val i = e.item
    Row(Modifier.fillMaxWidth().height(48.dp).padding(start = 20.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        val nome = when (p) {
            Painel.VELOCIDADE -> "Velocidade"; Painel.VOLUME -> "Volume"; Painel.SUAVIZAR -> "Suavizar o som"; Painel.COR -> "Cor"; Painel.LOOKS -> "Looks"; Painel.PASSAGEM -> "Passagem pelo preto"
            Painel.ESCREVER -> "Texto"; Painel.LETRA -> "Tamanho da letra"; Painel.TINTA -> "Cor da letra"; Painel.FORMATO -> "Formato do vídeo"; Painel.NENHUM -> ""
        }
        Text(nome, Modifier.weight(1f), Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
        Text("Pronto", Modifier.clip(RoundedCornerShape(18.dp)).clickable(role = Role.Button, onClick = fechar).padding(14.dp, 8.dp), Amarelo, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
    }
    val id = i?.id ?: 0L
    when (p) {
        Painel.FORMATO -> FichasCentro(Catalogo.quadros, e.filme.quadro) { e.fazer(acao("quadro", "valor" to it)) }
        Painel.VELOCIDADE -> {
            val v = when (i) { is Clipe -> i.velocidade; is Som -> i.velocidade; else -> 1.0 }
            FichasCentro(listOf("0,25×", "0,5×", "1×", "1,5×", "2×", "4×"), listOf(0.25, 0.5, 1.0, 1.5, 2.0, 4.0).indexOf(v)) { e.fazer(acao("velocidade", "id" to id, "valor" to listOf(0.25, 0.5, 1.0, 1.5, 2.0, 4.0)[it])) }
            Numero(e, "Velocidade", (v * 100).toFloat(), 25f, 400f, 100f, "%") { acao("velocidade", "id" to id, "valor" to it / 100.0) }
        }
        Painel.VOLUME -> {
            val v = when (i) { is Clipe -> if (i.mudo) 0f else i.volume; is Som -> i.volume; else -> 100f }
            Numero(e, "Volume", v, 0f, 200f, 100f, "%") { acao("volume", "id" to id, "valor" to it.toDouble()) }
            if (i is Clipe) Opcao(if (i.mudo) "Ligar o som" else "Tirar o som", i.mudo) { e.fazer(acao("mudo", "id" to id, "valor" to !i.mudo)) }
        }
        Painel.SUAVIZAR -> if (i is Som) {
            val teto = ((i.fim - i.inicio) / 100_000f).coerceIn(1f, 100f)
            Decimos(e, "Subir no começo", i.sobe, teto) { acao("suavizar", "id" to id, "sobe" to it, "desce" to i.desce) }
            Decimos(e, "Descer no fim", i.desce, teto) { acao("suavizar", "id" to id, "sobe" to i.sobe, "desce" to it) }
        }
        Painel.PASSAGEM -> if (i is Clipe) Decimos(e, "Duração", i.passagem, 40f) { acao("passagem", "id" to id, "valor" to it) }
        Painel.LOOKS -> if (i is Clipe) {
            FichasCentro(Catalogo.looks, i.look) { e.fazer(acao("look", "id" to id, "valor" to it)) }
            if (i.look > 0) Numero(e, "Força", i.valor("look_forca"), 0f, 100f, 100f, "%", cor = id) { acao("cor", "id" to id, "chave" to "look_forca", "valor" to it.toDouble()) }
        }
        Painel.COR -> if (i is Clipe) PainelCor(e, i)
        Painel.ESCREVER -> if (i is Texto) {
            var texto by remember(i.id) { mutableStateOf(i.texto) }
            BasicTextField(
                texto, { texto = it; e.arrastar(acao("escrever", "id" to id, "texto" to it), true) },
                Modifier.fillMaxWidth().padding(16.dp, 4.dp).clip(RoundedCornerShape(20.dp)).background(Color(0xFF252525)).padding(18.dp, 14.dp).semantics { contentDescription = "Escreva o texto" },
                textStyle = TextStyle(Color.White, 17.sp), cursorBrush = SolidColor(Amarelo), maxLines = 4,
            )
            DisposableEffect(i.id) { onDispose { e.soltar() } }
        }
        Painel.LETRA -> if (i is Texto) Numero(e, "Tamanho da letra", i.tamanho, 2f, 40f, 8f, "%") { acao("letra", "id" to id, "tamanho" to it.toDouble()) }
        Painel.TINTA -> if (i is Texto) {
            fun tinta(cor: Int, fundo: Boolean) = e.fazer(acao("tinta", "id" to id, "cor" to org.json.JSONArray(listOf(cor shr 16 and 255, cor shr 8 and 255, cor and 255)), "fundo" to fundo))
            Row(Modifier.padding(vertical = 8.dp), Arrangement.spacedBy(6.dp)) {
                TINTAS.forEachIndexed { n, c ->
                    val sim = i.cor and 0xFFFFFF == c
                    Box(
                        Modifier.size(44.dp).clip(CircleShape).clickable(role = Role.RadioButton) { tinta(c, i.fundo) }.semantics { contentDescription = listOf("Branco", "Preto", "Amarelo", "Vermelho", "Verde", "Azul", "Rosa")[n] }
                            .then(if (sim) Modifier.border(2.dp, Amarelo, CircleShape) else Modifier).padding(6.dp).background(Color(0xFF000000 or c.toLong()), CircleShape).border(1.dp, Color(0xFF6E6E6E), CircleShape),
                    )
                }
            }
            Opcao("Fundo escuro", i.fundo) { tinta(i.cor, !i.fundo) }
        }
        Painel.NENHUM -> {}
    }
}

/** Um controle de cor por vez, com os botões em fila como no editor de fotos. */
@Composable
private fun PainelCor(e: EdicaoVideo, c: Clipe) {
    // nitidez e afins dependem dos vizinhos de cada pixel: só valem para foto
    val controles = remember(c.foto) { Catalogo.controles.filter { c.foto || it.grupo != "Detalhes" } }
    var n by rememberSaveable { mutableIntStateOf(0) }
    val k = controles[n.coerceIn(controles.indices)]
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp), Arrangement.spacedBy(8.dp)) {
        controles.forEachIndexed { i, x ->
            val sim = x === k
            Box(
                Modifier.size(52.dp).clip(CircleShape).background(if (sim) Color.White else Color(0xFF252525)).then(if (c.valor(x.chave) != 0f && !sim) Modifier.border(2.dp, Amarelo, CircleShape) else Modifier)
                    .clickable(role = Role.Tab) { n = i },
                Alignment.Center,
            ) { Icone(x.chave, x.nome, 24.dp, if (sim) Color.Black else Color.White) }
        }
    }
    Numero(e, k.nome, c.valor(k.chave), k.min, 100f, 0f, "", cor = c.id) { acao("cor", "id" to c.id, "chave" to k.chave, "valor" to it.toDouble()) }
    if (!c.foto && e.filme.clipes.count { !it.foto } > 1) Opcao("Usar esta cor em todos os vídeos", false) { e.fazer(acao("cor_em_todos", "id" to c.id)) }
}

@Composable
private fun Numero(e: EdicaoVideo, nome: String, v: Float, min: Float, max: Float, padrao: Float, unidade: String, cor: Long? = null, a: (Float) -> String) {
    Rotulo(nome, v, unidade, sinal = min < 0)
    Regua(nome, v, min, max, padrao, { if (cor != null) e.arrastarCor(cor, a(it)) else e.arrastar(a(it)) }, { if (cor != null) e.soltarCor() else e.soltar() })
}

/** Um tempo curto, de décimo em décimo de segundo. */
@Composable
private fun Decimos(e: EdicaoVideo, nome: String, us: Long, teto: Float, a: (Long) -> String) {
    val v = us / 100_000f
    Text("$nome  %.1f s".format(v / 10), Modifier.padding(vertical = 4.dp), Color.White, fontSize = 14.sp, fontWeight = FontWeight.Medium)
    Regua(nome, v, 0f, teto, 0f, { e.arrastar(a(it.roundToInt() * 100_000L)) }, e::soltar)
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun FichasCentro(nomes: List<String>, escolhida: Int, escolher: (Int) -> Unit) =
    FlowRow(Modifier.widthIn(max = 600.dp).padding(16.dp, 6.dp), Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), Arrangement.spacedBy(8.dp)) { nomes.forEachIndexed { i, nome -> Opcao(nome, i == escolhida) { escolher(i) } } }

@Composable
private fun Exportar(e: EdicaoVideo, fechar: () -> Unit) {
    var menor by rememberSaveable { mutableIntStateOf(1080) }
    val ctx = LocalContext.current
    val indo = e.progresso >= 0
    Dialog({ if (!indo) fechar() }, DialogProperties(dismissOnClickOutside = !indo)) {
        Column(Modifier.widthIn(max = 420.dp).fillMaxWidth().vidro().verticalScroll(rememberScrollState()).padding(22.dp), Arrangement.spacedBy(12.dp)) {
            Text(if (indo) "Exportando ${(e.progresso * 100).roundToInt()}%" else "Exportar vídeo", color = Color.White, fontSize = 20.sp, fontWeight = FontWeight.SemiBold)
            if (indo) {
                Box(Modifier.fillMaxWidth().height(8.dp).clip(CircleShape).background(Color(0xFF3B3B3B))) { Box(Modifier.fillMaxWidth(e.progresso.coerceIn(0.02f, 1f)).fillMaxHeight().background(Amarelo, CircleShape)) }
                Text("Deixe o app aberto até terminar.", color = Color(0xFFC8C8C8), fontSize = 14.sp)
                BotaoDialogo("Cancelar", Modifier.align(Alignment.CenterHorizontally)) { e.cancelar(); fechar() }
            } else {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { for ((nome, l) in listOf("720p" to 720, "1080p" to 1080, "4K" to 2160)) Opcao(nome, menor == l, Modifier.weight(1f)) { menor = l } }
                val (w, h) = e.filme.tamanho(menor)
                Text("MP4, $w × $h, ${e.filme.quadros} quadros por segundo, ${tempo(e.filme.duracao)}", color = Color(0xFFC8C8C8), fontSize = 14.sp)
                Row(Modifier.fillMaxWidth(), Arrangement.SpaceEvenly) {
                    BotaoDialogo("Compartilhar") {
                        fechar()
                        e.exportar(menor) { ctx.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("video/mp4").putExtra(Intent.EXTRA_STREAM, it).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), null)) }
                    }
                    BotaoDialogo("Salvar") { fechar(); e.exportar(menor) {} }
                }
            }
        }
    }
}

@Composable
fun BotaoDialogo(nome: String, mod: Modifier = Modifier, f: () -> Unit) =
    Text(nome, mod.clip(RoundedCornerShape(20.dp)).clickable(role = Role.Button, onClick = f).padding(18.dp, 10.dp), Color.White, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
