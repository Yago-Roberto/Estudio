// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import android.graphics.Bitmap
import android.net.Uri
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import androidx.lifecycle.ViewModelProvider
import androidx.window.layout.FoldingFeature
import androidx.window.testing.layout.FoldingFeature
import androidx.window.testing.layout.TestWindowLayoutInfo
import androidx.window.testing.layout.WindowLayoutInfoPublisherRule
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowLooper
import java.io.File
import java.util.concurrent.TimeUnit

/** Tablet, celular deitado e dobrável: tudo à mão, nada atravessando a dobra, e a edição continua ao dobrar. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36])
class TelaGrandeTest {
    @get:Rule(order = 0) val janela = WindowLayoutInfoPublisherRule()
    @get:Rule(order = 1) val tela = createAndroidComposeRule<MainActivity>()
    private val modelo get() = ViewModelProvider(tela.activity)[Modelo::class.java]

    private fun espera(c: () -> Boolean) = tela.waitUntil(20_000) { ShadowLooper.idleMainLooper(20, TimeUnit.MILLISECONDS); acordar(); c() }

    private fun abrir(): Edicao {
        val fotos = System.getProperty("estudio.fotos").orEmpty()
        val f = if (fotos.isNotEmpty()) File(fotos, "torre.jpg") else File(tela.activity.cacheDir, "cena.png").apply {
            outputStream().use { Bitmap.createBitmap(900, 600, Bitmap.Config.ARGB_8888).apply { eraseColor(0xFF6688AA.toInt()) }.compress(Bitmap.CompressFormat.PNG, 100, it) }
        }
        tela.runOnUiThread { modelo.abrir(Uri.fromFile(f), Ferramenta.Ajustar) }
        espera { modelo.edicao?.let { it.imagem != null && it.looks.isNotEmpty() } == true }
        return modelo.edicao!!
    }

    private fun print(nome: String) {
        val pasta = System.getProperty("estudio.prints").orEmpty()
        if (pasta.isEmpty()) return
        Thread.sleep(400)
        ShadowLooper.idleMainLooper(300, TimeUnit.MILLISECONDS)
        tela.waitForIdle()
        File(pasta, "$nome.png").outputStream().use { tela.onRoot().captureToImage().asAndroidBitmap().compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    /** Em cada ferramenta, os botões de cima, os de baixo e a foto aparecem inteiros. */
    private fun tudoCabe(prefixo: String) {
        val inteira = tela.onRoot().getBoundsInRoot()
        for (pro in listOf(false, true)) for (f in listOf("Ajustar", "Looks", "Cortar", "Apagar objeto") + if (pro) listOf("Máscaras", "Moldura") else emptyList()) {
            if (modelo.pro != pro) tela.onNodeWithContentDescription("Modo Pro").performClick()
            tela.onNodeWithContentDescription(f).performClick()
            tela.waitForIdle()
            val foto = tela.onNodeWithTag("palco").getBoundsInRoot()
            assertTrue("$f: foto ${foto.width} x ${foto.height}", foto.width >= 280.dp && foto.height >= 200.dp)
            for (b in listOf(tela.onNodeWithText("Salvar"), tela.onNodeWithContentDescription("Mais opções"), tela.onNodeWithContentDescription("Modo Pro"), tela.onNodeWithContentDescription("Cortar"), tela.onNodeWithContentDescription("Apagar objeto"))) {
                val r = b.getBoundsInRoot()
                assertTrue("$f: $r fora de $inteira", r.left >= inteira.left && r.right <= inteira.right && r.top >= inteira.top && r.bottom <= inteira.bottom)
                assertTrue("$f: $r em cima da foto $foto", r.right <= foto.left || r.left >= foto.right || r.bottom <= foto.top || r.top >= foto.bottom)
            }
            print("$prefixo-${if (pro) "pro-" else ""}${f.take(4).trim().lowercase()}")
        }
    }

    @Config(qualifiers = "pt-rBR-w1280dp-h800dp-land-night-hdpi")
    @Test fun tabletDeitado() {
        print("tablet-inicio")
        abrir()
        // todos os primeiros controles à vista, sem escolher um por vez
        for (c in listOf("Exposição", "Contraste", "Realces")) tela.onNodeWithContentDescription(c).assertExists()
        tudoCabe("tablet")
    }

    @Config(qualifiers = "pt-rBR-w800dp-h1280dp-port-night-hdpi")
    @Test fun tabletEmPe() { abrir(); tudoCabe("tabletpe") }

    @Config(qualifiers = "pt-rBR-w891dp-h411dp-land-night-xhdpi")
    @Test fun celularDeitado() { print("deitado-inicio"); abrir(); tudoCabe("deitado") }

    private fun dobrar(meio: Boolean, vertical: Boolean) = tela.runOnUiThread {
        janela.overrideWindowLayoutInfo(TestWindowLayoutInfo(listOf(FoldingFeature(
            activity = tela.activity, state = if (meio) FoldingFeature.State.HALF_OPENED else FoldingFeature.State.FLAT,
            orientation = if (vertical) FoldingFeature.Orientation.VERTICAL else FoldingFeature.Orientation.HORIZONTAL,
        ))))
    }

    /** Dobrar no meio da edição muda a arrumação e não perde nada. */
    private fun dobrando(vertical: Boolean, prefixo: String) {
        val e = abrir()
        tela.runOnUiThread { e.definir("contraste", 25f); e.soltar() }
        dobrar(false, vertical)
        tudoCabe("$prefixo-aberto")
        // o painel aberto continua aberto
        tela.onNodeWithContentDescription("Ajustar").performClick()
        tela.onNodeWithText("Curva").performClick()
        tela.onNodeWithTag("curva").assertExists()
        dobrar(true, vertical)
        tela.waitForIdle()
        tela.onNodeWithTag("curva").assertExists()
        tudoCabe("$prefixo-meio")
        val foto = tela.onNodeWithTag("palco").getBoundsInRoot()
        val inteira = tela.onRoot().getBoundsInRoot()
        assertTrue("a foto passa da dobra: $foto", if (vertical) foto.right <= inteira.width / 2 + 1.dp else foto.bottom <= inteira.height / 2 + 1.dp)
        assertSame(e, modelo.edicao)
        assertEquals(25f, e.estado.valor("contraste"))
        assertEquals(Ferramenta.Moldura, e.ferramenta)
    }

    @Config(qualifiers = "pt-rBR-w673dp-h841dp-port-night-xhdpi")
    @Test fun dobravelLivro() = dobrando(true, "livro")

    @Config(qualifiers = "pt-rBR-w841dp-h673dp-land-night-xhdpi")
    @Test fun dobravelMesa() = dobrando(false, "mesa")

    @Config(qualifiers = "pt-rBR-w412dp-h960dp-port-night-xhdpi")
    @Test fun flip() = dobrando(false, "flip")
}
