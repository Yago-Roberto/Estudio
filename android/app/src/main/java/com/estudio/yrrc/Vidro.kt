// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.BlurEffect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.TileMode
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionOnScreen
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** O que está desenhado na tela, para os menus e as janelas embaçarem o que fica atrás deles. */
class Fundo(val camada: GraphicsLayer) {
    /** Quantos vidros estão abertos. Sem nenhum, a tela é desenhada direto. */
    var usos by mutableIntStateOf(0)
    var canto by mutableStateOf(Offset.Zero)
    /** A camada já tem a tela: antes disso o vidro sairia vazio. */
    var pronta by mutableStateOf(false)
}

val LocalFundo = staticCompositionLocalOf<Fundo?> { null }

@Composable
fun rememberFundo(): Fundo = rememberGraphicsLayer().let { remember(it) { Fundo(it) } }

/** Marca a tela que fica atrás dos vidros. */
fun Modifier.atrasDoVidro(f: Fundo) = onGloballyPositioned { f.canto = it.positionOnScreen() }.drawWithContent {
    if (f.usos > 0) {
        f.camada.record { this@drawWithContent.drawContent() }
        drawLayer(f.camada)
        f.pronta = true
    } else { drawContent(); f.pronta = false }
}

val CantoVidro = RoundedCornerShape(28.dp)

/** Vidro fosco da One UI: a tela de trás embaçada, com um véu escuro ou claro por cima. */
fun Modifier.vidro(): Modifier = composed {
    val f = LocalFundo.current
    val escuro = MaterialTheme.colorScheme.background.luminance() < 0.5f
    val veu = if (escuro) Color(0xC72E2E2E) else Color(0xC7FFFFFF)
    // sem a tela de trás o véu fica inteiro, para o texto continuar legível
    if (f == null) return@composed clip(CantoVidro).drawBehind { drawRect(veu.copy(alpha = 1f)) }
    val borrada = rememberGraphicsLayer()
    var canto by remember { mutableStateOf<Offset?>(null) }
    DisposableEffect(f) { f.usos++; onDispose { f.usos-- } }
    onGloballyPositioned { canto = it.positionOnScreen() }.clip(CantoVidro).drawBehind {
        val c = canto
        if (c != null && f.pronta) {
            // a cor da base da tela: a camada pode ter pedaços transparentes
            drawRect(if (escuro) Color.Black else Color.White)
            borrada.renderEffect = BlurEffect(32.dp.toPx(), 32.dp.toPx(), TileMode.Clamp)
            borrada.record { translate(f.canto.x - c.x, f.canto.y - c.y) { drawLayer(f.camada) } }
            drawLayer(borrada)
        }
        drawRect(veu)
    }
}

/** Menu de vidro. Entre grupos de itens vai um [Pontilhado]. */
@Composable
fun MenuVidro(aberto: Boolean, fechar: () -> Unit, itens: @Composable ColumnScope.() -> Unit) =
    DropdownMenu(aberto, fechar, Modifier.vidro().widthIn(min = 220.dp), shape = CantoVidro, containerColor = Color.Transparent, tonalElevation = 0.dp, shadowElevation = 0.dp, content = itens)

@Composable
fun ItemVidro(nome: String, f: () -> Unit) =
    Box(Modifier.fillMaxWidth().heightIn(min = 52.dp).clickable(role = Role.Button, onClick = f).padding(horizontal = 26.dp), Alignment.CenterStart) {
        Text(nome, color = MaterialTheme.colorScheme.onSurface, fontSize = 17.sp)
    }

@Composable
fun Pontilhado() {
    val cor = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.4f)
    Canvas(Modifier.fillMaxWidth().padding(horizontal = 16.dp).height(9.dp)) {
        drawLine(cor, Offset(0f, center.y), Offset(size.width, center.y), 1.5.dp.toPx(), StrokeCap.Round, PathEffect.dashPathEffect(floatArrayOf(0.1f, 5.dp.toPx())))
    }
}
