// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.media.AudioDeviceInfo
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts.OpenMultipleDocuments
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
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
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.core.content.ContextCompat
import org.json.JSONArray
import kotlin.math.log10
import kotlin.math.roundToInt

private enum class PainelSom { NENHUM, VOLUME, FADE, VELOCIDADE }

val TIPOS_SOM = arrayOf("audio/*", "video/*", "application/ogg")

private val Vermelho = Color(0xFFFF4D4D)

/** Pede o microfone só na hora de gravar, e segue se a pessoa deixar. */
@Composable
fun rememberMicrofone(m: Modelo, seguir: () -> Unit): () -> Unit {
    val ctx = LocalContext.current
    val pedir = rememberLauncherForActivityResult(RequestPermission()) { if (it) seguir() else m.recado = "Sem o microfone não dá para gravar. Você pode liberar nas configurações do app" }
    return { if (ContextCompat.checkSelfPermission(ctx, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) seguir() else pedir.launch(Manifest.permission.RECORD_AUDIO) }
}

@Composable
fun EditorAudio(m: Modelo, e: EdicaoAudio) {
    var painel by rememberSaveable { mutableStateOf(PainelSom.NENHUM) }
    /** Os pedaços que o painel aberto muda. */
    var alvos by rememberSaveable { mutableStateOf(listOf<Long>()) }
    var efeitos by rememberSaveable { mutableStateOf(false) }
    var exportar by rememberSaveable { mutableStateOf(false) }
    var opcoes by remember { mutableStateOf<FaixaSom?>(null) }
    val sons = rememberLauncherForActivityResult(OpenMultipleDocuments()) { if (it.isNotEmpty()) m.maisSons(it) }
    val gravar = rememberMicrofone(m) { e.gravar() }
    val fechaPainel = { painel = PainelSom.NENHUM; alvos = emptyList() }
    LaunchedEffect(e.pedaco, e.faixa) { if (painel != PainelSom.NENHUM && e.pedaco !in alvos && (e.pedaco != 0L || e.faixaEscolhida?.pedacos?.none { it.id in alvos } != false)) fechaPainel() }
    TelaAcesa(e.tocando || e.gravando != null || e.trabalho != null)
    BackHandler {
        when {
            e.gravando != null -> e.terminarGravacao(true)
            painel != PainelSom.NENHUM -> fechaPainel()
            e.aberto != null -> e.fecharEfeito(e.aberto!!.direto)
            e.pedaco != 0L || e.trecho != null -> e.largar()
            else -> m.voltar()
        }
    }
    fun abrir(p: PainelSom) { alvos = e.alcance(); if (alvos.isNotEmpty()) painel = p }

    val segura = WindowInsets.safeDrawing
    val g = e.gravando
    if (g != null) { TelaGravar(e, g, Modifier.fillMaxSize().windowInsetsPadding(segura)); return }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val dobra = dobraAtual()
        val qual = arranjo(maxWidth, maxHeight, dobra)
        // no tablet os controles do efeito ficam do lado e valem na hora
        val direto = qual == Arranjo.TABLET
        val topo = @Composable { Topo(m, e) { exportar = true } }
        val baixa = maxHeight < 700.dp
        val medida = when (qual) {
            Arranjo.EM_PE -> if (maxWidth >= 600.dp) MedidaFaixa(188.dp, 130.dp, true) else MedidaFaixa(0.dp, if (baixa) 72.dp else 104.dp, false)
            Arranjo.LIVRO -> MedidaFaixa(0.dp, 104.dp, false)
            Arranjo.DEITADO, Arranjo.MESA -> MedidaFaixa(184.dp, 68.dp, false)
            Arranjo.TABLET -> MedidaFaixa(188.dp, 130.dp, true)
        }
        val linha = @Composable { mod: Modifier -> LinhaAudio(e, medida, mod, { opcoes = it }) { Embaixo(e, gravar) { sons.launch(TIPOS_SOM) } } }
        val ferramentas = @Composable { mod: Modifier -> Ferramentas(e, mod, ::abrir) { efeitos = true } }
        val aberto = @Composable { mod: Modifier -> PainelAberto(e, painel, alvos, mod, fechaPainel) }
        val temPainel = painel != PainelSom.NENHUM
        val comEfeito = e.aberto != null && !direto

        when (qual) {
            Arranjo.EM_PE -> Column(Modifier.fillMaxSize().windowInsetsPadding(segura)) {
                if (comEfeito) TelaEfeito(e, Modifier.fillMaxSize()) else {
                    topo()
                    linha(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 12.dp))
                    if (!baixa) MapaSom(e, Modifier.fillMaxWidth().padding(12.dp, 0.dp))
                    Tempo(e, Modifier.align(Alignment.CenterHorizontally).padding(top = 8.dp))
                    Comandos(e, 64.dp, Modifier.fillMaxWidth(), gravar)
                    if (temPainel) aberto(Modifier.fillMaxWidth()) else ferramentas(Modifier.fillMaxWidth())
                }
            }
            Arranjo.DEITADO -> if (comEfeito) TelaEfeito(e, Modifier.fillMaxSize().windowInsetsPadding(segura), deitada = true) else Column(Modifier.fillMaxSize().windowInsetsPadding(segura)) {
                topo()
                linha(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 12.dp))
                if (temPainel) aberto(Modifier.fillMaxWidth()) else Row(Modifier.fillMaxWidth().height(72.dp).padding(horizontal = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                    Tempo(e, Modifier.width(136.dp))
                    Comandos(e, 52.dp, Modifier, gravar)
                    ferramentas(Modifier.weight(1f))
                }
            }
            Arranjo.TABLET -> Column(Modifier.fillMaxSize().windowInsetsPadding(segura)) {
                topo()
                Row(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 12.dp), Arrangement.spacedBy(12.dp)) {
                    Column(Modifier.weight(1f).fillMaxHeight()) {
                        linha(Modifier.weight(1f).fillMaxWidth())
                        MapaSom(e, Modifier.fillMaxWidth())
                        if (temPainel) aberto(Modifier.fillMaxWidth())
                        Row(Modifier.fillMaxWidth().height(84.dp), verticalAlignment = Alignment.CenterVertically) {
                            Tempo(e, Modifier.width(140.dp))
                            Comandos(e, 58.dp, Modifier, gravar)
                            ferramentas(Modifier.weight(1f))
                        }
                    }
                    Lateral(e, Modifier.width(358.dp).fillMaxHeight().padding(bottom = 10.dp)) { efeitos = true }
                }
            }
            Arranjo.LIVRO -> Row(Modifier.fillMaxSize()) {
                Column(Modifier.width(dobra!!.inicio).fillMaxHeight().windowInsetsPadding(segura.only(WindowInsetsSides.Vertical + WindowInsetsSides.Left))) {
                    topo()
                    linha(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 12.dp))
                    Tempo(e, Modifier.align(Alignment.CenterHorizontally))
                    Comandos(e, 60.dp, Modifier.fillMaxWidth(), gravar)
                }
                Spacer(Modifier.width(dobra.fim - dobra.inicio))
                Column(Modifier.weight(1f).fillMaxHeight().windowInsetsPadding(segura.only(WindowInsetsSides.Vertical + WindowInsetsSides.Right))) {
                    if (comEfeito) TelaEfeito(e, Modifier.fillMaxSize()) else {
                        Lateral(e, Modifier.weight(1f).fillMaxWidth().padding(12.dp, 10.dp), soLista = true) { efeitos = true }
                        MapaSom(e, Modifier.fillMaxWidth().padding(horizontal = 12.dp))
                        if (temPainel) aberto(Modifier.fillMaxWidth()) else ferramentas(Modifier.fillMaxWidth())
                    }
                }
            }
            Arranjo.MESA -> Column(Modifier.fillMaxSize()) {
                Column(Modifier.height(dobra!!.inicio).fillMaxWidth().windowInsetsPadding(segura.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Top))) {
                    topo()
                    linha(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 12.dp))
                }
                Spacer(Modifier.height(dobra.fim - dobra.inicio))
                Column(Modifier.weight(1f).fillMaxWidth().windowInsetsPadding(segura.only(WindowInsetsSides.Horizontal + WindowInsetsSides.Bottom)), Arrangement.SpaceEvenly) {
                    if (comEfeito) TelaEfeito(e, Modifier.fillMaxSize()) else {
                        MapaSom(e, Modifier.fillMaxWidth().padding(horizontal = 12.dp))
                        Tempo(e, Modifier.align(Alignment.CenterHorizontally))
                        Comandos(e, 64.dp, Modifier.fillMaxWidth(), gravar)
                        if (temPainel) aberto(Modifier.fillMaxWidth()) else ferramentas(Modifier.fillMaxWidth())
                    }
                }
            }
        }
        if (efeitos) FolhaEfeitos(e, direto, { p, ids -> painel = p; alvos = ids }) { efeitos = false }
    }
    opcoes?.let { f -> OpcoesFaixa(e, f, { painel = PainelSom.VOLUME; alvos = emptyList(); opcoes = null }, { opcoes = null; e.largar(); efeitos = true }) { opcoes = null } }
    if (exportar) ExportarSom(e) { exportar = false }
    e.trabalho?.let { t ->
        Dialog({}, DialogProperties(dismissOnClickOutside = false, dismissOnBackPress = false)) {
            Column(Modifier.widthIn(max = 420.dp).fillMaxWidth().vidro().padding(22.dp), Arrangement.spacedBy(14.dp)) {
                Text(t, color = Color.White, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
                Box(Modifier.fillMaxWidth().height(8.dp).clip(CircleShape).background(Color(0xFF3B3B3B)).semantics { contentDescription = "${(e.progresso * 100).roundToInt()}%" }) { Box(Modifier.fillMaxWidth(e.progresso.coerceIn(0.02f, 1f)).fillMaxHeight().background(Amarelo, CircleShape)) }
                BotaoDialogo("Cancelar", Modifier.align(Alignment.CenterHorizontally)) { e.cancelar() }
            }
        }
    }
}

@Composable
private fun Topo(m: Modelo, e: EdicaoAudio, exportar: () -> Unit) = Row(Modifier.fillMaxWidth().height(60.dp).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
    Toque("voltar", "Voltar", true) { m.voltar() }
    Text(e.nome, Modifier.weight(1f).padding(horizontal = 6.dp), Cinza, fontSize = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
    val pode = e.mesa.duracao > 0
    // vindo de um vídeo, o som pronto volta para ele
    if (e.doVideo != null) Pilha("todos", "Pronto", pode, true) { m.devolverAoVideo() } else Pilha("exportar", "Exportar", pode, false) { e.pausar(); exportar() }
}

@Composable
private fun Pilha(icone: String, nome: String, ligado: Boolean, forte: Boolean = false, mod: Modifier = Modifier, f: () -> Unit) = Row(
    mod.height(44.dp).clip(RoundedCornerShape(22.dp)).background(if (forte && ligado) Color.White else Color(0xFF252525)).clickable(ligado, role = Role.Button, onClick = f).padding(horizontal = 16.dp),
    Arrangement.spacedBy(8.dp), Alignment.CenterVertically,
) {
    val cor = if (!ligado) Color(0xFF6E6E6E) else if (forte) Color.Black else Color.White
    Icone(icone, null, 20.dp, cor)
    Text(nome, color = cor, fontSize = 15.sp, fontWeight = FontWeight.Medium, maxLines = 1)
}

/** Embaixo das faixas: o botão de faixa nova e o que está marcado. */
@Composable
private fun Embaixo(e: EdicaoAudio, gravar: () -> Unit, abrir: () -> Unit) = Row(Modifier.fillMaxWidth().padding(vertical = 12.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
    var menu by remember { mutableStateOf(false) }
    Box {
        Pilha("mais", "Nova faixa", true) { menu = true }
        MenuVidro(menu, { menu = false }) {
            ItemVidro("Abrir um som") { menu = false; abrir() }
            ItemVidro("Gravar") { menu = false; gravar() }
            ItemVidro("Faixa vazia") { menu = false; e.fazer(acao("nova_faixa", "nome" to "Faixa ${e.mesa.faixas.size + 1}")); e.mesa.faixas.lastOrNull()?.let { e.escolherFaixa(it.id) } }
        }
    }
    val t = e.trecho
    if (e.mesa.duracao > 0) Text(
        if (t != null) "${tempoSom(t.first)} a ${tempoSom(t.second)} (${tempoSom(t.second - t.first)})" else "Segure e arraste na onda para marcar um trecho",
        Modifier.weight(1f).padding(start = 14.dp), if (t != null) Color(0xFFD0D0D0) else Color(0xFF8A8A8A), fontSize = 13.sp, textAlign = androidx.compose.ui.text.style.TextAlign.End, maxLines = 2,
    ) else Text("Abra um som ou grave para começar", Modifier.weight(1f).padding(start = 14.dp), Color(0xFF8A8A8A), fontSize = 13.sp, maxLines = 2)
}

@Composable
private fun Tempo(e: EdicaoAudio, mod: Modifier) = Row(mod, verticalAlignment = Alignment.Bottom) {
    TempoApagado(e.pos, 22.sp, Modifier.alignByBaseline())
    Text(" / ${tempoSom(e.mesa.duracao)}", Modifier.alignByBaseline(), Cinza, fontSize = 13.sp, maxLines = 1)
}

/** O tempo como no Gravador da Samsung: os zeros da frente ficam apagados. */
@Composable
private fun TempoApagado(t: Long, letra: androidx.compose.ui.unit.TextUnit, mod: Modifier) {
    val s = tempoSom(t)
    val n = s.indexOfFirst { it in '1'..'9' }.let { if (it < 0 || it > s.length - 3) s.length - 3 else it }
    Text(androidx.compose.ui.text.buildAnnotatedString {
        pushStyle(androidx.compose.ui.text.SpanStyle(Color(0xFF6E6E6E)))
        append(s.take(n))
        pop()
        append(s.drop(n))
    }, mod, Color.White, fontSize = letra, maxLines = 1, style = TextStyle(fontFeatureSettings = "tnum"))
}

@Composable
private fun Comandos(e: EdicaoAudio, lado: Dp, mod: Modifier, gravar: () -> Unit) = Row(mod.height(lado + 14.dp), Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally), Alignment.CenterVertically) {
    Toque("desfazer", "Desfazer", e.mesa.desfaz) { e.desfazer() }
    Toque("refazer", "Refazer", e.mesa.refaz) { e.refazer() }
    val pode = e.mesa.duracao > 0
    Box(Modifier.size(lado).clip(CircleShape).background(if (pode) Color.White else Color(0xFF3B3B3B)).clickable(pode, role = Role.Button) { if (e.tocando) e.pausar() else e.tocar() }, Alignment.Center) {
        Icone(if (e.tocando) "pausar" else "tocar", if (e.tocando) "Pausar" else "Tocar", lado * 0.45f, if (pode) Color.Black else Color(0xFF8A8A8A))
    }
    Box(Modifier.size(lado * 0.84f).clip(CircleShape).background(Color(0xFF252525)).clickable(role = Role.Button, onClick = gravar).semantics { contentDescription = "Gravar" }, Alignment.Center) { Box(Modifier.size(lado * 0.32f).background(Vermelho, CircleShape)) }
    Box(Modifier.size(48.dp).clip(CircleShape).background(if (e.repetir) Color(0xFF3B3B3B) else Color.Transparent).clickable(role = Role.Switch) { e.trocarRepetir() }, Alignment.Center) { Icone("voltas", if (e.repetir) "Parar de repetir" else "Repetir", 24.dp, if (e.repetir) Amarelo else Color.White) }
}

@Composable
private fun Ferramentas(e: EdicaoAudio, mod: Modifier, abrir: (PainelSom) -> Unit, efeitos: () -> Unit) = Row(mod.horizontalScroll(rememberScrollState()).padding(8.dp, 4.dp), Arrangement.spacedBy(2.dp, Alignment.CenterHorizontally), Alignment.CenterVertically) {
    val f = e.faixaEscolhida
    val tem = f != null && f.pedacos.isNotEmpty()
    if (e.trecho != null) {
        BotaoFerramenta("tesoura", "Cortar") { e.noTrecho("cortar") }
        BotaoFerramenta("duplicar", "Copiar") { e.noTrecho("copiar", false) }
        BotaoFerramenta("colar", "Colar", e.mesa.copiado) { e.colar() }
        BotaoFerramenta("silencio", "Silenciar") { e.noTrecho("silenciar", false) }
        BotaoFerramenta("aparar", "Aparar") { e.noTrecho("manter") }
        BotaoFerramenta("efeito", "Efeitos", f = efeitos)
        BotaoFerramenta("volume", "Volume") { abrir(PainelSom.VOLUME) }
        BotaoFerramenta("lixo", "Apagar") { e.noTrecho("apagar") }
    } else {
        var menu by remember { mutableStateOf(false) }
        val p = e.pedacoEscolhido
        BotaoFerramenta("dividir", "Dividir", e.mesa.duracao > 0) { e.dividir() }
        BotaoFerramenta("volume", "Volume", f != null) { abrir(PainelSom.VOLUME) }
        BotaoFerramenta("fade", "Fade", tem) { abrir(PainelSom.FADE) }
        BotaoFerramenta("efeito", "Efeitos", tem, efeitos)
        if (p != null) {
            BotaoFerramenta("duplicar", "Duplicar") { e.fazer(acao("duplicar", "ids" to JSONArray(listOf(p.id)))) }
            if (e.mesa.faixas.size > 1) Box {
                BotaoFerramenta("todos", "Faixa") { menu = true }
                MenuVidro(menu, { menu = false }) {
                    e.mesa.faixas.filter { it.id != e.faixa }.forEach { x -> ItemVidro("Levar para ${x.nome}") { menu = false; e.fazer(acao("mover", "id" to p.id, "faixa" to x.id, "inicio" to p.inicio)) } }
                }
            }
        }
        if (e.mesa.copiado) BotaoFerramenta("colar", "Colar", f != null) { e.colar() }
        BotaoFerramenta("lixo", "Apagar", p != null) { p?.let { e.fazer(acao("tirar", "ids" to JSONArray(listOf(it.id)))) } }
    }
}

// ---- painéis ----

@Composable
private fun PainelAberto(e: EdicaoAudio, p: PainelSom, ids: List<Long>, mod: Modifier, fechar: () -> Unit) = Column(mod.verticalScroll(rememberScrollState()).padding(bottom = 8.dp), horizontalAlignment = Alignment.CenterHorizontally) {
    Row(Modifier.fillMaxWidth().height(48.dp).padding(start = 20.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(when (p) { PainelSom.FADE -> "Fade"; PainelSom.VELOCIDADE -> "Velocidade"; else -> "Volume" }, Modifier.weight(1f), Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
        Text("Pronto", Modifier.clip(RoundedCornerShape(18.dp)).clickable(role = Role.Button, onClick = fechar).padding(14.dp, 8.dp), Amarelo, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
    }
    val meus = ids.mapNotNull { e.mesa.pedaco(it) }
    val q = meus.firstOrNull()
    val j = JSONArray(ids)
    when (p) {
        PainelSom.VOLUME -> {
            if (q != null) AjusteSom("Volume do som", q.ganho, -40f, 24f, 0f, 0.5f, ::decibeis, { e.arrastar(acao("ganho", "ids" to j, "valor" to it.toDouble())) }, e::soltar)
            e.faixaEscolhida?.let { f -> AjusteSom("Volume da faixa ${f.nome}", f.ganho, -40f, 12f, 0f, 0.5f, ::decibeis, { e.arrastar(acao("ganho_faixa", "id" to f.id, "valor" to it.toDouble())) }, e::soltar) }
        }
        PainelSom.FADE -> if (q != null) {
            val teto = (meus.maxOf { it.duracao } / TAXA.toFloat()).coerceIn(0.2f, 20f)
            fun s(v: Float) = "%.1f s".format(v).replace('.', ',')
            AjusteSom("Sobe no começo", q.sobe / TAXA.toFloat(), 0f, teto, 0f, 0.1f, ::s, { e.arrastar(acao("fade", "ids" to j, "sobe" to (it * TAXA).toLong(), "desce" to q.desce)) }, e::soltar)
            AjusteSom("Desce no fim", q.desce / TAXA.toFloat(), 0f, teto, 0f, 0.1f, ::s, { e.arrastar(acao("fade", "ids" to j, "sobe" to q.sobe, "desce" to (it * TAXA).toLong())) }, e::soltar)
        }
        PainelSom.VELOCIDADE -> if (q != null) {
            val v = listOf(0.5, 0.75, 1.0, 1.25, 1.5, 2.0)
            FichasCentro(v.map { "%.2f".format(it).trimEnd('0').trimEnd('.', ',').replace('.', ',') + "×" }, v.indexOf(q.velocidade)) { e.velocidade(ids, v[it]) }
            // refazer o som leva tempo: só ao soltar
            var vivo by remember(q.velocidade) { mutableStateOf(q.velocidade.toFloat() * 100) }
            AjusteSom("Velocidade, com o mesmo tom", vivo, 25f, 400f, 100f, 1f, { "%.0f%%".format(it) }, { vivo = it }) { if (vivo.roundToInt() != (q.velocidade * 100).roundToInt()) e.velocidade(ids, vivo.roundToInt() / 100.0) }
        }
        PainelSom.NENHUM -> {}
    }
}

/** Um valor com o nome em cima e a régua da Galeria embaixo. */
@Composable
fun AjusteSom(nome: String, v: Float, min: Float, max: Float, padrao: Float, passo: Float, texto: (Float) -> String, mudar: (Float) -> Unit, soltar: () -> Unit) = Column(Modifier.widthIn(max = 560.dp).fillMaxWidth().padding(vertical = 4.dp)) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp), Arrangement.SpaceBetween) {
        Text(nome, Modifier.weight(1f), Color.White, fontSize = 15.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(texto(v), color = Color(0xFFD0D0D0), fontSize = 15.sp, maxLines = 1)
    }
    Regua(nome, v / passo, min / passo, max / passo, padrao / passo, { mudar((it * passo).coerceIn(min, max)) }, soltar)
}

@Composable
private fun OpcoesFaixa(e: EdicaoAudio, f: FaixaSom, volume: () -> Unit, efeitos: () -> Unit, fechar: () -> Unit) {
    var nome by remember { mutableStateOf<String?>(null) }
    Dialog(fechar) {
        Column(Modifier.widthIn(max = 380.dp).fillMaxWidth().vidro().padding(vertical = 16.dp)) {
            Text(f.nome, Modifier.padding(26.dp, 6.dp), Color.White, fontSize = 19.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
            val n = nome
            if (n == null) {
                ItemVidro("Volume da faixa", volume)
                ItemVidro("Efeitos da faixa", efeitos)
                ItemVidro("Mudar o nome") { nome = f.nome }
                Pontilhado()
                ItemVidro("Apagar faixa") { fechar(); e.fazer(acao("tirar_faixa", "id" to f.id)) }
            } else {
                BasicTextField(
                    n, { nome = it.take(60) }, Modifier.fillMaxWidth().padding(20.dp, 8.dp).clip(RoundedCornerShape(20.dp)).background(Color(0x33000000)).padding(18.dp, 14.dp).semantics { contentDescription = "Nome da faixa" },
                    textStyle = TextStyle(Color.White, 17.sp), cursorBrush = SolidColor(Amarelo), singleLine = true,
                )
                Row(Modifier.fillMaxWidth(), Arrangement.SpaceEvenly) {
                    BotaoDialogo("Cancelar", f = fechar)
                    BotaoDialogo("Guardar") { fechar(); if (n.isNotBlank()) e.fazer(acao("nome_faixa", "id" to f.id, "nome" to n)) }
                }
            }
        }
    }
}

// ---- gravar ----

@Composable
private fun TelaGravar(e: EdicaoAudio, g: Gravando, mod: Modifier) = BoxWithConstraints(mod) {
    val deitada = maxHeight < 480.dp
    val tempo = @Composable {
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            TempoApagado(g.duracao, if (deitada) 46.sp else 62.sp, Modifier)
            Text(if (g.pausada) "Em pausa" else "Gravando", Modifier.semantics { liveRegion = LiveRegionMode.Polite }, if (g.pausada) Cinza else Color(0xFFFF8A8A), fontSize = 15.sp)
        }
    }
    val onda = @Composable { m: Modifier ->
        Canvas(m) {
            // a agulha fica a dois terços e a onda corre para trás
            val x = size.width * 0.62f
            val passo = PASSO_ONDA.toPx()
            val n = g.onda.size / 2
            drawLine(Color(0xFF6E6E6E), Offset(x, size.height / 2), Offset(size.width, size.height / 2), 1.dp.toPx(), pathEffect = PathEffect.dashPathEffect(floatArrayOf(4.dp.toPx(), 4.dp.toPx())))
            desenharOnda(Color(0xFFFF6B6B), x - (x / passo).toInt() * passo, x - 1f) { px -> val i = n - 1 - ((x - 1f - px) / passo).toInt(); if (i < 0) 0f to 0f else g.onda[i * 2] to g.onda[i * 2 + 1] }
            desenharAgulha(Color(0xFFFF8A8A), x, 0f, size.height)
        }
    }
    val nivel = @Composable { m: Modifier ->
        Column(m) {
            val db = 20 * log10(g.nivel.coerceAtLeast(0.001f))
            Box(Modifier.fillMaxWidth().height(9.dp).clip(CircleShape).background(Color(0xFF2B2B2B)).semantics { contentDescription = "Nível do microfone" }) {
                Box(Modifier.fillMaxWidth(((db + 60) / 60).coerceIn(0f, 1f)).fillMaxHeight().background(if (db > -3) Vermelho else if (db > -9) Amarelo else Color(0xFF3CC48D), CircleShape))
            }
            Row(Modifier.fillMaxWidth().padding(top = 6.dp), Arrangement.SpaceBetween) { listOf("−60", "−40", "−20", "0 dB").forEach { Text(it, color = Cinza, fontSize = 12.sp) } }
        }
    }
    val microfone = @Composable {
        var menu by remember { mutableStateOf(false) }
        Box {
            Pilha("micro", e.microfone?.apelido ?: "Microfone", e.microfones.size > 1 || e.microfone != null) { if (e.microfones.size > 1) menu = true }
            MenuVidro(menu, { menu = false }) { e.microfones.forEach { d -> ItemVidro(d.apelido) { menu = false; e.usarMicrofone(d) } } }
        }
    }
    var certeza by remember { mutableStateOf(false) }
    val botoes = @Composable {
        Row(horizontalArrangement = Arrangement.spacedBy(32.dp), verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.size(56.dp).clip(CircleShape).background(Color(0xFF252525)).clickable(role = Role.Button) { if (g.duracao > 5 * TAXA) certeza = true else e.terminarGravacao(false) }, Alignment.Center) { Icone("fechar", "Descartar", 24.dp, Color.White) }
            Box(Modifier.size(84.dp).clip(CircleShape).border(4.dp, Color.White, CircleShape).clickable(role = Role.Button) { e.terminarGravacao(true) }.semantics { contentDescription = "Terminar" }, Alignment.Center) { Box(Modifier.size(30.dp).background(Vermelho, RoundedCornerShape(8.dp))) }
            Box(Modifier.size(56.dp).clip(CircleShape).background(Color(0xFF252525)).clickable(role = Role.Button) { e.pausarGravacao() }, Alignment.Center) { Icone(if (g.pausada) "micro" else "pausar", if (g.pausada) "Continuar" else "Pausar", 24.dp, Color.White) }
        }
    }
    if (deitada) Row(Modifier.fillMaxSize().padding(20.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1.3f).fillMaxHeight(), Arrangement.SpaceEvenly) { onda(Modifier.fillMaxWidth().weight(1f)); nivel(Modifier.fillMaxWidth().padding(end = 24.dp, top = 10.dp)) }
        Column(Modifier.weight(1f).fillMaxHeight(), Arrangement.SpaceEvenly, Alignment.CenterHorizontally) { tempo(); microfone(); botoes() }
    } else Column(Modifier.fillMaxSize().padding(vertical = 24.dp), Arrangement.SpaceBetween, Alignment.CenterHorizontally) {
        Spacer(Modifier.height(16.dp))
        tempo()
        onda(Modifier.fillMaxWidth().weight(1f, false).height(220.dp))
        nivel(Modifier.widthIn(max = 560.dp).fillMaxWidth().padding(horizontal = 24.dp))
        microfone()
        botoes()
    }
    if (certeza) Dialog({ certeza = false }) {
        Column(Modifier.widthIn(max = 380.dp).fillMaxWidth().vidro().padding(22.dp), Arrangement.spacedBy(12.dp)) {
            Text("Descartar esta gravação?", color = Color.White, fontSize = 19.sp, fontWeight = FontWeight.SemiBold)
            Text("Os ${tempoSom(g.duracao)} gravados serão apagados.", color = Color(0xFFC8C8C8), fontSize = 15.sp)
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceEvenly) { BotaoDialogo("Continuar") { certeza = false }; BotaoDialogo("Descartar") { certeza = false; e.terminarGravacao(false) } }
        }
    }
}

private val AudioDeviceInfo.apelido get() = when (type) {
    AudioDeviceInfo.TYPE_BUILTIN_MIC -> "Microfone do aparelho"
    AudioDeviceInfo.TYPE_WIRED_HEADSET -> "Microfone do fone"
    else -> "Microfone USB"
}

// ---- exportar ----

@Composable
private fun ExportarSom(e: EdicaoAudio, fechar: () -> Unit) {
    var qual by rememberSaveable { mutableIntStateOf(0) }
    val f = CatalogoSom.formatos[qual]
    var qualidade by rememberSaveable(qual) { mutableIntStateOf(1) }
    var volume by rememberSaveable { mutableIntStateOf(0) }
    val ctx = LocalContext.current
    val pedido = """{"formato":"${f.chave}","qualidade":${f.qualidades[qualidade]},"volume":${listOf("null", "-16", "-14")[volume]}}"""
    fun vai(depois: (android.net.Uri) -> Unit) { fechar(); e.exportar(f, pedido, depois) }
    Dialog(fechar) {
        Column(Modifier.widthIn(max = 440.dp).fillMaxWidth().vidro().verticalScroll(rememberScrollState()).padding(20.dp), Arrangement.spacedBy(10.dp)) {
            Text("Exportar áudio", color = Color.White, fontSize = 20.sp, fontWeight = FontWeight.SemiBold)
            Grupo("Formato", CatalogoSom.formatos.map { it.nome }, qual) { qual = it }
            Grupo("Qualidade", f.qualidades.map { if (it > 32) "$it kbps" else "$it bits" }, qualidade) { qualidade = it }
            Grupo("Volume final", listOf("Como está", "Podcast", "Streaming"), volume) { volume = it }
            val mb = e.tamanho(pedido) / 1_000_000f
            Text(
                listOf("O volume sai como você ouve aqui.", "Podcast ajusta para −16 LUFS.", "Streaming ajusta para −14 LUFS.")[volume] + "\n${(e.mesa.duracao / TAXA).let { "%d:%02d".format(it / 60, it % 60) }}, cerca de ${"%.1f".format(mb).replace('.', ',')} MB",
                color = Color(0xFFC8C8C8), fontSize = 14.sp, lineHeight = 20.sp,
            )
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceEvenly) {
                BotaoDialogo("Compartilhar") { vai { ctx.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType(f.mime).putExtra(Intent.EXTRA_STREAM, it).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), null)) } }
                BotaoDialogo("Salvar") { vai { } }
            }
        }
    }
}

@Composable
private fun Grupo(nome: String, opcoes: List<String>, escolhida: Int, escolher: (Int) -> Unit) {
    Text(nome, color = Color(0xFFC8C8C8), fontSize = 14.sp)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        opcoes.forEachIndexed { i, o ->
            val sim = i == escolhida
            Box(Modifier.weight(1f).height(42.dp).clip(RoundedCornerShape(21.dp)).background(if (sim) Color.White else Color(0x24FFFFFF)).clickable(role = Role.RadioButton) { escolher(i) }.semantics { this.selected = sim }, Alignment.Center) {
                Text(o, color = if (sim) Color.Black else Color.White, fontSize = 14.sp, maxLines = 1)
            }
        }
    }
}

// ---- efeitos ----

/** Um efeito da folha: ou abre os controles dele, ou faz na hora. */
private val GRUPOS = listOf(
    "Limpar" to listOf("ruido", "estalos", "zumbido"), "Volume" to listOf("normalizar", "compressor", "fade"),
    "Som" to listOf("equalizador", "sala", "eco"), "Tempo e tom" to listOf("velocidade", "tom", "inverter"),
)

@Composable
private fun FolhaEfeitos(e: EdicaoAudio, direto: Boolean, painel: (PainelSom, List<Long>) -> Unit, fechar: () -> Unit) {
    val f = e.faixaEscolhida ?: return fechar()
    val parte = if (e.trecho != null) "Só o trecho" else if (e.pedaco != 0L && f.pedacos.size > 1) "Só este som" else null
    var inteira by rememberSaveable { mutableStateOf(parte == null) }
    fun usar(c: String) {
        fechar()
        val soTrecho = !inteira
        fun ids() = if (inteira) f.pedacos.map { it.id } else e.alcance()
        when (c) {
            "normalizar" -> (if (inteira) Alvo(f.id) else e.alvo(false))?.let { e.normalizar(it) }
            "inverter" -> ids().takeIf { it.isNotEmpty() }?.let { e.fazer(acao("inverter", "ids" to JSONArray(it))) }
            "fade" -> painel(PainelSom.FADE, ids())
            "velocidade" -> painel(PainelSom.VELOCIDADE, ids())
            else -> e.porEfeito(CatalogoSom.efeito(c), !soTrecho, direto)
        }
    }
    Dialog(fechar, DialogProperties(usePlatformDefaultWidth = false)) {
        BoxWithConstraints(Modifier.fillMaxSize().clickable(null, null, onClick = fechar).windowInsetsPadding(WindowInsets.safeDrawing).padding(12.dp)) {
            val colunas = if (maxHeight < 520.dp) 6 else 3
            Column(Modifier.align(if (maxWidth > 600.dp) Alignment.Center else Alignment.BottomCenter).widthIn(max = if (colunas == 6) 720.dp else 480.dp).fillMaxWidth().vidro().clickable(null, null) {}.verticalScroll(rememberScrollState()).padding(20.dp), Arrangement.spacedBy(8.dp)) {
                Text("Efeitos na faixa ${f.nome}", color = Color.White, fontSize = 20.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (parte != null) Row(Modifier.padding(vertical = 4.dp), Arrangement.spacedBy(8.dp)) { Opcao("Faixa inteira", inteira) { inteira = true }; Opcao(parte, !inteira) { inteira = false } }
                if (!direto) {
                    val a = Alvo(f.id)
                    ListaEfeitos(e, a) { fechar(); e.abrirEfeito(a, it.id, false) }
                    e.pedacoEscolhido?.takeIf { it.efeitos.isNotEmpty() }?.let { p -> Text("Só neste som", color = Color(0xFFC8C8C8), fontSize = 14.sp); val b = Alvo(f.id, listOf(p.id)); ListaEfeitos(e, b) { fechar(); e.abrirEfeito(b, it.id, false) } }
                }
                val celula = @Composable { c: String, mod: Modifier ->
                    val (icone, nome) = when (c) {
                        "normalizar" -> "volume" to "Normalizar"; "fade" -> "fade" to "Fade"; "velocidade" -> "tempo" to "Velocidade"; "inverter" -> "espelhar" to "Inverter"
                        else -> CatalogoSom.efeito(c).let { it.icone to it.nome }
                    }
                    Column(mod.height(68.dp).clip(RoundedCornerShape(20.dp)).background(Color(0x14FFFFFF)).clickable(role = Role.Button) { usar(c) }, Arrangement.spacedBy(6.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
                        Icone(icone, null, 24.dp, Color.White)
                        Text(nome, color = Color.White, fontSize = 13.sp, maxLines = 1)
                    }
                }
                if (colunas == 3) GRUPOS.forEach { (g, l) ->
                    Text(g, Modifier.padding(top = 4.dp), Color(0xFFC8C8C8), fontSize = 14.sp)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { l.forEach { celula(it, Modifier.weight(1f)) } }
                } else GRUPOS.flatMap { it.second }.chunked(6).forEach { l -> Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) { l.forEach { celula(it, Modifier.weight(1f)) } } }
            }
        }
    }
}

/** Os efeitos em uso, cada um com a chave de ligar. */
@Composable
fun ListaEfeitos(e: EdicaoAudio, a: Alvo, abrir: (EfeitoSom) -> Unit) = Column {
    e.efeitosDe(a).forEach { x ->
        Row(Modifier.fillMaxWidth().height(52.dp).clip(RoundedCornerShape(16.dp)).background(if (e.aberto?.id == x.id) Color(0x14FFFFFF) else Color.Transparent).clickable(role = Role.Button) { abrir(x) }.padding(horizontal = 4.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
            Icone(x.tipo.icone, null, 22.dp, if (x.ligado) Color.White else Cinza)
            Column(Modifier.weight(1f)) {
                Text(x.tipo.nome, color = if (x.ligado) Color.White else Cinza, fontSize = 15.sp, maxLines = 1)
                Text(x.resumo, color = Cinza, fontSize = 12.sp, maxLines = 1)
            }
            Chave("${x.tipo.nome} ligado", x.ligado) { e.ligarEfeito(a, x.id, it) }
        }
    }
}

@Composable
fun Chave(nome: String, sim: Boolean, mudar: (Boolean) -> Unit) = Box(Modifier.size(52.dp, 44.dp).clickable(role = Role.Switch) { mudar(!sim) }.semantics { contentDescription = nome; toggleableState = androidx.compose.ui.state.ToggleableState(sim) }, Alignment.Center) {
    Box(Modifier.size(44.dp, 26.dp).background(if (sim) Color.White else Color(0xFF3B3B3B), CircleShape).padding(3.dp), if (sim) Alignment.CenterEnd else Alignment.CenterStart) { Box(Modifier.size(20.dp).background(if (sim) Color(0xFF0F1B3D) else Color(0xFFA3A3A3), CircleShape)) }
}

/** O painel do lado: os efeitos da faixa e os controles do que está aberto. */
@Composable
private fun Lateral(e: EdicaoAudio, mod: Modifier, soLista: Boolean = false, por: () -> Unit) = Column(mod.verticalScroll(rememberScrollState()), Arrangement.spacedBy(10.dp)) {
    val f = e.faixaEscolhida
    val cartao = Modifier.fillMaxWidth().clip(RoundedCornerShape(26.dp)).background(Color(0xE6171717)).padding(16.dp)
    if (f == null) { Text("Abra um som ou grave para começar", cartao, Cinza, fontSize = 15.sp); return@Column }
    Column(cartao, Arrangement.spacedBy(6.dp)) {
        val abrir = { a: Alvo, x: EfeitoSom -> if (e.aberto?.id != x.id) e.abrirEfeito(a, x.id, !soLista) }
        Text("Efeitos da faixa ${f.nome}", color = Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
        val a = Alvo(f.id)
        if (f.efeitos.isEmpty()) Text("Nenhum por enquanto", color = Cinza, fontSize = 14.sp)
        ListaEfeitos(e, a) { abrir(a, it) }
        e.pedacoEscolhido?.takeIf { it.efeitos.isNotEmpty() }?.let { p ->
            Text("Só no som escolhido", Modifier.padding(top = 4.dp), Color(0xFFC8C8C8), fontSize = 14.sp)
            val b = Alvo(f.id, listOf(p.id))
            ListaEfeitos(e, b) { abrir(b, it) }
        }
        Pilha("mais", "Pôr efeito", f.pedacos.isNotEmpty(), f = por)
    }
    val x = e.efeito
    if (!soLista && x != null) Column(cartao, Arrangement.spacedBy(6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(x.tipo.nome, Modifier.weight(1f), Color.White, fontSize = 16.sp, fontWeight = FontWeight.SemiBold)
            Toque("lixo", "Tirar o efeito", true) { e.aberto?.let { e.tirarEfeito(it.alvo, it.id) } }
        }
        ControlesEfeito(e, x)
    }
}

/** A tela de um efeito, com o antes e o depois. */
@Composable
private fun TelaEfeito(e: EdicaoAudio, mod: Modifier, deitada: Boolean = false) = Column(mod) {
    val x = e.efeito ?: return@Column
    val a = e.aberto ?: return@Column
    Row(Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Toque("voltar", "Cancelar e voltar", true) { e.fecharEfeito(false) }
        Text(x.tipo.nome, Modifier.weight(1f).padding(horizontal = 6.dp), Color.White, fontSize = 17.sp)
        Toque("lixo", "Tirar o efeito", true) { e.tirarEfeito(a.alvo, a.id); e.fecharEfeito(true) }
    }
    val ondas = @Composable { m: Modifier ->
        val (de, ate) = remember(a.id) { e.janela }
        var antes by remember(a.id) { mutableStateOf<OndaSom?>(null) }
        var depois by remember(a.id) { mutableStateOf<OndaSom?>(null) }
        LaunchedEffect(a.id) { antes = e.ondaPronta(de, ate, a.id) }
        LaunchedEffect(a.id, e.versao) { kotlinx.coroutines.delay(120); e.ondaPronta(de, ate, 0)?.let { depois = it } }
        val cor = e.mesa.faixa(a.alvo.faixa)?.cor ?: CORES_FAIXA[0]
        Column(m, Arrangement.spacedBy(6.dp)) {
            if (x.tipo.chave != "equalizador" || deitada) { Text("Antes", color = Cinza, fontSize = 13.sp); Previa(antes, Color(0xFF2B2B2B), Color(0xFFB0B0B0)); Text("Depois", color = Cinza, fontSize = 13.sp) }
            Previa(depois, cor.fundo, cor.onda)
            Row(Modifier.padding(top = 6.dp), Arrangement.spacedBy(8.dp)) {
                Opcao("Ouvir antes", e.tocando && e.semEfeito, Modifier.weight(1f)) { if (e.tocando && e.semEfeito) e.pausar() else e.ouvir(true) }
                Opcao("Ouvir depois", e.tocando && !e.semEfeito, Modifier.weight(1f)) { if (e.tocando && !e.semEfeito) e.pausar() else e.ouvir(false) }
            }
        }
    }
    val rodape = @Composable {
        Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), Arrangement.SpaceEvenly) { BotaoDialogo("Cancelar") { e.fecharEfeito(false) }; BotaoDialogo("Aplicar") { e.fecharEfeito(true) } }
    }
    if (deitada) Row(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 12.dp), Arrangement.spacedBy(16.dp)) {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) { ondas(Modifier.fillMaxWidth()); rodape() }
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()), Arrangement.spacedBy(6.dp)) { ControlesEfeito(e, x) }
    } else {
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 12.dp), Arrangement.spacedBy(10.dp)) {
            ondas(Modifier.fillMaxWidth())
            ControlesEfeito(e, x)
        }
        rodape()
    }
}

@Composable
private fun Previa(o: OndaSom?, fundo: Color, onda: Color) = Canvas(Modifier.fillMaxWidth().height(92.dp).clip(RoundedCornerShape(12.dp)).background(fundo)) {
    if (o != null) desenharOnda(onda, 0f, size.width) { x -> val i = (x / size.width * o.colunas).toInt().coerceIn(0, o.colunas - 1); o.maior(i) to o.media(i) }
}

@Composable
private fun ControlesEfeito(e: EdicaoAudio, x: EfeitoSom) {
    if (x.tipo.chave == "equalizador") { Equalizador(e, x); return }
    x.tipo.controles.forEach { c ->
        if (c.max - c.min == 1f && c.passo == 1f) Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Text(c.nome, Modifier.weight(1f), Color.White, fontSize = 15.sp)
            Chave(c.nome, x.valor(c.chave) >= 0.5f) { e.valores(c.chave to if (it) 1f else 0f); e.soltar() }
        } else AjusteSom(c.nome, x.valor(c.chave), c.min, c.max, c.padrao, c.passo, c::texto, { e.valores(c.chave to it) }, e::soltar)
    }
    if (x.tipo.chave == "ruido") {
        if (x.amostra) Pilha("fechar", "Parar de usar a amostra", true) { e.amostra(false) }
        else if (e.trecho != null) Pilha("onda", "Usar o trecho marcado como amostra", true) { e.amostra(true) }
        else Text("Marque um trecho só com o ruído antes de abrir este efeito, e ele aprende o que tirar.", Modifier.padding(horizontal = 20.dp), Cinza, fontSize = 13.sp, lineHeight = 18.sp)
    }
}
