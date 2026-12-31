// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import android.graphics.BitmapFactory
import android.text.format.DateUtils
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts.OpenDocument
import androidx.activity.result.contract.ActivityResultContracts.PickMultipleVisualMedia
import androidx.activity.result.contract.ActivityResultContracts.PickVisualMedia
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import java.io.File

@Composable
fun App(m: Modelo) {
    val e = m.edicao
    val fundo = rememberFundo()
    CompositionLocalProvider(LocalFundo provides fundo) { Box(Modifier.fillMaxSize().atrasDoVidro(fundo).background(MaterialTheme.colorScheme.background)) {
        val v = m.video
        if (v != null || e != null) Brilho(if (v != null) v.miniaturas.values.firstOrNull() else e?.imagem.takeIf { e?.ferramenta != Ferramenta.Mascaras })
        if (v != null) EditorVideo(m, v) else if (e != null) Editor(m, e) else Inicio(m)
        val texto = m.ocupado ?: m.recado
        if (m.ocupado == null && m.recado != null) LaunchedEffect(m.recado) { delay(4000); m.recado = null }
        AnimatedVisibility(texto != null, Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(24.dp, 96.dp), enter = fadeIn(), exit = fadeOut()) {
            // guarda a última frase, para ela não sumir antes da animação
            var fica by remember { mutableStateOf("") }
            if (texto != null) fica = texto
            Text(
                fica, Modifier.clip(RoundedCornerShape(24.dp)).background(Color(0xFF3B3B3B)).padding(22.dp, 13.dp).semantics { liveRegion = LiveRegionMode.Polite },
                Color.White, fontSize = 15.sp, textAlign = TextAlign.Center,
            )
        }
    } }
}

@Composable
private fun Inicio(m: Modelo) = BoxWithConstraints {
    // janela baixa: celular deitado ou tela dividida
    val baixa = maxHeight < 480.dp
    val larga = maxWidth >= 840.dp
    val cores = MaterialTheme.colorScheme
    var ferramenta by rememberSaveable { mutableStateOf(Ferramenta.Ajustar) }
    val galeria = rememberLauncherForActivityResult(PickVisualMedia()) { if (it != null) m.abrir(it, ferramenta) }
    val arquivos = rememberLauncherForActivityResult(OpenDocument()) { if (it != null) m.abrir(it, Ferramenta.Ajustar) }
    val clipes = rememberLauncherForActivityResult(PickMultipleVisualMedia()) { m.novoVideo(it) }
    fun escolher(f: Ferramenta) {
        ferramenta = f
        galeria.launch(PickVisualMediaRequest(PickVisualMedia.ImageOnly))
    }
    val recentes = remember(m.lista, m.filmes) { (m.lista + m.filmes).sortedByDescending { if (it is Projeto) it.quando else (it as FilmeGuardado).quando } }
    LazyVerticalGrid(
        GridCells.Adaptive(if (larga) 220.dp else 160.dp), Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.safeDrawing),
        contentPadding = PaddingValues(if (larga) 32.dp else 12.dp, 0.dp, if (larga) 32.dp else 12.dp, 32.dp), horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(18.dp),
    ) {
        item(span = { GridItemSpan(maxLineSpan) }) {
            Box(Modifier.fillMaxWidth().height(if (baixa) 84.dp else 190.dp), Alignment.Center) { Text("Estúdio", Modifier.semantics { heading() }, fontSize = if (baixa) 28.sp else 38.sp, fontWeight = FontWeight.SemiBold) }
        }
        item(span = { GridItemSpan(maxLineSpan) }) {
            Row(Modifier.wrapContentWidth().widthIn(max = 640.dp), Arrangement.spacedBy(10.dp)) {
                Acao("foto", "Editar foto") { escolher(Ferramenta.Ajustar) }
                Acao("video", "Editar vídeo") { clipes.launch(PickVisualMediaRequest(PickVisualMedia.ImageAndVideo)) }
                Acao("apagar", "Apagar objeto") { escolher(Ferramenta.Apagar) }
                // o seletor de fotos nem sempre mostra RAW; pelos arquivos dá para abrir qualquer um
                Acao("pasta", "Abrir RAW") { arquivos.launch(arrayOf("image/*", "application/octet-stream")) }
            }
        }
        item(span = { GridItemSpan(maxLineSpan) }) {
            Text(
                if (recentes.isEmpty()) "Suas edições aparecem aqui" else "Projetos recentes",
                Modifier.fillMaxWidth().padding(12.dp, 10.dp, 12.dp, 0.dp), cores.onSurfaceVariant, fontSize = 14.sp, fontWeight = FontWeight.Medium,
                textAlign = if (recentes.isEmpty()) TextAlign.Center else TextAlign.Start,
            )
        }
        items(recentes, { if (it is Projeto) it.origem else (it as FilmeGuardado).id }) { p ->
            val mod = Modifier.animateItem()
            if (p is Projeto) CartaoProjeto(p.nome, p.quando, m.capa(p), null, "Tirar da lista", { m.tirar(p) }, mod) { m.abrir(android.net.Uri.parse(p.origem), Ferramenta.Ajustar) }
            else if (p is FilmeGuardado) CartaoProjeto(p.nome, p.quando, m.capaFilme(p.id), p.duracao, "Apagar projeto", { m.tirarFilme(p.id) }, mod) { m.abrirVideo(p.id) }
        }
    }
}

@Composable
private fun RowScope.Acao(icone: String, nome: String, toque: () -> Unit) {
    Column(
        Modifier.weight(1f).height(96.dp).clip(RoundedCornerShape(26.dp)).background(MaterialTheme.colorScheme.surfaceContainerLow).clickable(role = Role.Button, onClick = toque),
        Arrangement.spacedBy(8.dp, Alignment.CenterVertically), Alignment.CenterHorizontally,
    ) {
        Icone(icone, null, 28.dp, MaterialTheme.colorScheme.primary)
        Text(nome, Modifier.padding(horizontal = 4.dp), fontSize = 13.sp, lineHeight = 16.sp, fontWeight = FontWeight.Medium, maxLines = 2, textAlign = TextAlign.Center)
    }
}

@Composable
private fun CartaoProjeto(nome: String, quando: Long, arquivo: File, duracao: Long?, tirar: String, aoTirar: () -> Unit, mod: Modifier, abrir: () -> Unit) {
    var menu by remember { mutableStateOf(false) }
    val capa by produceState<ImageBitmap?>(null, arquivo, quando) {
        value = withContext(Dispatchers.IO) { BitmapFactory.decodeFile(arquivo.path)?.asImageBitmap() }
    }
    Column(mod.clip(RoundedCornerShape(22.dp)).combinedClickable(onLongClickLabel = "Opções", onLongClick = { menu = true }) { abrir() }) {
        Box(Modifier.fillMaxWidth().aspectRatio(1.45f).clip(RoundedCornerShape(22.dp)).background(MaterialTheme.colorScheme.surfaceContainerHigh)) {
            capa?.let { Image(it, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop) }
            if (duracao != null) Text(
                (duracao / SEGUNDO).let { "%d:%02d".format(it / 60, it % 60) },
                Modifier.align(Alignment.BottomEnd).padding(10.dp).clip(RoundedCornerShape(10.dp)).background(Color(0xAA000000)).padding(8.dp, 2.dp), Color.White, fontSize = 12.sp,
            )
        }
        Text(nome, Modifier.padding(8.dp, 8.dp, 8.dp, 0.dp), fontSize = 15.sp, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(
            if (System.currentTimeMillis() - quando < DateUtils.MINUTE_IN_MILLIS) "Agora"
            else DateUtils.getRelativeTimeSpanString(quando, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS).toString(),
            Modifier.padding(8.dp, 0.dp, 8.dp, 6.dp), MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 13.sp,
        )
        MenuVidro(menu, { menu = false }) {
            ItemVidro(tirar) { menu = false; aoTirar() }
        }
    }
}
