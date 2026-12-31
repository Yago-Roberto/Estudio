// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.net.Uri
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTouchInput
import androidx.lifecycle.ViewModelProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowLooper
import java.io.File
import java.util.concurrent.TimeUnit


/** O app inteiro com o motor de verdade: abrir, ajustar, cortar, apagar, guardar e reabrir. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "pt-rBR-w411dp-h891dp-night-xxhdpi")
class TelaTest {
    @get:Rule val tela = createAndroidComposeRule<MainActivity>()
    private val modelo get() = ViewModelProvider(tela.activity)[Modelo::class.java]

    /** Céu liso com um poste vermelho em 60% da largura. */
    private fun cena(): File = File(tela.activity.cacheDir, "cena.png").apply {
        val b = Bitmap.createBitmap(900, 600, Bitmap.Config.ARGB_8888)
        Canvas(b).run {
            for (y in 0 until 600) drawLine(0f, y + .5f, 900f, y + .5f, Paint().apply { color = Color.rgb(90 + y / 10, 130 + y / 12, 190) })
            drawRect(534f, 0f, 546f, 600f, Paint().apply { color = Color.rgb(220, 20, 20) })
        }
        outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    /** O motor trabalha em outras linhas: espera a condição, deixando a tela andar. */
    private fun espera(c: () -> Boolean) = tela.waitUntil(20_000) { ShadowLooper.idleMainLooper(20, TimeUnit.MILLISECONDS); acordar(); c() }

    /** O app de um teste herda a lista do anterior. */
    @Before fun limpar() {
        espera { modelo.lista.isNotEmpty() || Projetos(tela.activity).lista().isEmpty() }
        tela.runOnUiThread { modelo.lista.forEach { modelo.tirar(it) } }
        espera { modelo.lista.isEmpty() }
    }

    private fun abrir(f: File, ferramenta: Ferramenta = Ferramenta.Ajustar): Edicao {
        // os testes dividem a mesma pasta de dados: outro pode ter deixado o modo Pro ligado
        tela.runOnUiThread { if (modelo.pro) modelo.trocarPro(); modelo.abrir(Uri.fromFile(f), ferramenta) }
        espera { modelo.edicao?.let { it.origem == Uri.fromFile(f).toString() && it.imagem != null } == true }
        return modelo.edicao!!
    }

    private fun print(nome: String) {
        val pasta = System.getProperty("estudio.prints").orEmpty()
        if (pasta.isEmpty()) return
        tela.waitForIdle()
        File(pasta, "$nome.png").outputStream().use { tela.onRoot().captureToImage().asAndroidBitmap().compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    private fun vermelhos(e: Edicao): Int {
        val b = e.imagem!!.asAndroidBitmap()
        val p = IntArray(b.width * b.height).also { b.getPixels(it, 0, b.width, 0, 0, b.width, b.height) }
        return p.count { Color.red(it) > 170 && Color.green(it) < 80 }
    }

    @Test fun reguaMudaOControleEDesfazVolta() {
        val e = abrir(cena())
        tela.onAllNodes(androidx.compose.ui.test.hasContentDescription("Exposição") and androidx.compose.ui.test.hasProgressBarRangeInfo(androidx.compose.ui.semantics.ProgressBarRangeInfo(0f, -100f..100f)))[0]
            .performTouchInput { down(center); repeat(10) { moveBy(Offset(-30f, 0f)) }; up() }
        assertTrue("exposição ${e.estado.valor("exposicao")}", e.estado.valor("exposicao") > 5)
        tela.onNodeWithContentDescription("Desfazer").performClick()
        assertEquals(0f, e.estado.valor("exposicao"))
        tela.onNodeWithContentDescription("Refazer").performClick()
        assertTrue(e.estado.valor("exposicao") > 5)
        tela.onNodeWithText("Reverter").performClick()
        assertFalse(e.estado.mudou)
    }

    @Test fun pintarApagaOPoste() {
        val e = abrir(cena(), Ferramenta.Apagar)
        espera { e.vista == Motor.INTEIRA }
        val antes = vermelhos(e)
        assertTrue("$antes", antes > 2000)
        for (modo in listOf("Linha", "Pincel")) {
            tela.onNodeWithText(modo).performClick()
            tela.onNodeWithTag("palco").performTouchInput {
                val m = 8 * 3f
                val w = width - m * 2
                val (x, h) = (m + w * 0.6f) to w * 600 / 900
                down(Offset(x, (height - h) / 2 - 4))
                repeat(12) { moveBy(Offset(0f, (h + 8) / 12)) }
                up()
            }
            assertEquals(1, e.estado.apagados)
            espera { !e.apagando }
            assertTrue("$modo deixou ${vermelhos(e)}", vermelhos(e) < antes / 50)
            tela.onNodeWithContentDescription("Desfazer").performClick()
            espera { vermelhos(e) == antes }
        }
    }

    @Test fun alcaCorta() {
        val e = abrir(cena())
        tela.onNodeWithContentDescription("Cortar").performClick()
        tela.waitForIdle()
        tela.onNodeWithTag("palco").performTouchInput {
            val m = 20 * 3f
            down(Offset(width - m, height / 2f))
            repeat(10) { moveBy(Offset(-(width - m * 2) / 20, 0f)) }
            up()
        }
        assertTrue("${e.estado.largura}", e.estado.largura in 435..465)
        assertEquals(600, e.estado.altura)
        tela.onNodeWithContentDescription("Girar").performClick()
        assertEquals(600 to 900, e.estado.largura to e.estado.altura)
        tela.onNodeWithText("1:1").performClick()
        assertEquals(600 to 600, e.estado.largura to e.estado.altura)
    }

    @Test fun guardaEReabre() {
        val f = cena()
        val e = abrir(f)
        tela.runOnUiThread { e.definir("contraste", 30f); e.soltar(); modelo.voltar() }
        espera { modelo.edicao == null && modelo.lista.isNotEmpty() }
        tela.onNodeWithText("cena").performClick()
        espera { modelo.edicao?.imagem != null }
        assertEquals(30f, modelo.edicao!!.estado.valor("contraste"))
        tela.runOnUiThread { modelo.voltar() }
        espera { modelo.edicao == null }
        tela.runOnUiThread { modelo.tirar(modelo.lista.first()) }
        espera { modelo.lista.isEmpty() }
        assertTrue("a foto original não pode sumir", f.exists())
    }

    @Test fun arquivoRuimAvisa() {
        val f = File(tela.activity.cacheDir, "ruim.jpg").apply { writeText("isto não é uma foto") }
        tela.runOnUiThread { modelo.abrir(Uri.fromFile(f), Ferramenta.Ajustar) }
        espera { modelo.recado != null }
        assertEquals(null, modelo.edicao)
    }

    /** Prints das telas com fotos de verdade: ESTUDIO_FOTOS e ESTUDIO_PRINTS dizem as pastas. */
    @Test fun prints() {
        val fotos = System.getProperty("estudio.fotos").orEmpty()
        org.junit.Assume.assumeTrue(fotos.isNotEmpty())
        for (n in listOf("gato", "flor", "cafe")) { abrir(File(fotos, "$n.jpg")); tela.runOnUiThread { modelo.voltar() }; espera { modelo.edicao == null } }
        espera { modelo.lista.size == 3 }
        Thread.sleep(800); ShadowLooper.idleMainLooper(300, TimeUnit.MILLISECONDS); print("1-inicio")
        val e = abrir(File(fotos, "torre.jpg"))
        tela.runOnUiThread { e.definir("sombras", 40f); e.soltar(); e.definir("exposicao", 12f); e.soltar() }
        Thread.sleep(1500); ShadowLooper.idleMainLooper(300, TimeUnit.MILLISECONDS); print("2-ajustar")
        tela.onNodeWithContentDescription("Looks").performClick()
        tela.onNodeWithContentDescription("Dourado").performClick()
        espera { e.looks.isNotEmpty() }
        Thread.sleep(800); ShadowLooper.idleMainLooper(300, TimeUnit.MILLISECONDS); print("3-looks")
        tela.onNodeWithContentDescription("Cortar").performClick()
        Thread.sleep(800); ShadowLooper.idleMainLooper(300, TimeUnit.MILLISECONDS); print("4-cortar")
        val g = abrir(File(fotos, "foguete.jpg"), Ferramenta.Apagar)
        espera { g.vista == Motor.INTEIRA }
        tela.onNodeWithText("Linha").performClick()
        tela.onNodeWithTag("palco").performTouchInput {
            val m = 8 * 3f; val w = width - m * 2; val h = w * 854 / 1280; val y = (height - h) / 2
            down(Offset(m + w * .697f, y + h * .27f)); repeat(8) { moveBy(Offset(w * .023f / 8, h * .73f / 8)) }
        }
        print("5-apagando")
        tela.onNodeWithTag("palco").performTouchInput { up() }
        espera { !g.apagando }
        Thread.sleep(300); ShadowLooper.idleMainLooper(300, TimeUnit.MILLISECONDS); print("6-apagado")
        tela.onNodeWithContentDescription("Mais opções").performClick()
        tela.onNodeWithText("Salvar como…").performClick()
        tela.waitForIdle()
        tela.onNodeWithText("4096 px").assertExists()
        tela.onNodeWithText("1280 × 854 pixels").assertExists()
    }
}
