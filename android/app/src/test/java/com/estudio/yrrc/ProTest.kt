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
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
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

/** O modo Pro pela tela, com o motor de verdade. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "pt-rBR-w411dp-h891dp-night-xxhdpi")
class ProTest {
    @get:Rule val tela = createAndroidComposeRule<MainActivity>()
    private val modelo get() = ViewModelProvider(tela.activity)[Modelo::class.java]

    /** O app de um teste herda a lista do anterior. */
    @Before fun limpar() {
        espera { modelo.lista.isNotEmpty() || Projetos(tela.activity).lista().isEmpty() }
        tela.runOnUiThread { modelo.lista.forEach { modelo.tirar(it) } }
        espera { modelo.lista.isEmpty() }
    }

    private fun espera(c: () -> Boolean) = tela.waitUntil(30_000) { ShadowLooper.idleMainLooper(20, TimeUnit.MILLISECONDS); acordar(); c() }

    /** Uma foto de verdade quando há a pasta delas; senão, uma bola laranja num fundo azul. */
    private fun abrir(nome: String = "torre.jpg"): Edicao {
        val fotos = System.getProperty("estudio.fotos").orEmpty()
        val f = if (fotos.isNotEmpty()) File(fotos, nome) else File(tela.activity.cacheDir, "$nome.png").apply {
            val b = Bitmap.createBitmap(900, 600, Bitmap.Config.ARGB_8888)
            Canvas(b).run {
                drawColor(Color.rgb(120, 160, 215))
                drawRect(0f, 420f, 900f, 600f, Paint().apply { color = Color.rgb(70, 110, 50) })
                drawCircle(450f, 330f, 150f, Paint().apply { color = Color.rgb(230, 120, 30); isAntiAlias = true })
            }
            outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }
        }
        tela.runOnUiThread { modelo.abrir(Uri.fromFile(f), Ferramenta.Ajustar) }
        espera { modelo.edicao?.let { it.origem == Uri.fromFile(f).toString() && it.imagem != null && it.looks.isNotEmpty() } == true }
        return modelo.edicao!!
    }

    private fun print(nome: String) {
        val pasta = System.getProperty("estudio.prints").orEmpty()
        if (pasta.isEmpty()) return
        Thread.sleep(500)
        if (tela.mainClock.autoAdvance) { ShadowLooper.idleMainLooper(300, TimeUnit.MILLISECONDS); tela.waitForIdle() }
        File(pasta, "$nome.png").outputStream().use { tela.onAllNodes(androidx.compose.ui.test.isRoot()).run { get(fetchSemanticsNodes().lastIndex) }.captureToImage().asAndroidBitmap().compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    private fun pro() {
        if (!modelo.pro) tela.onNodeWithContentDescription("Modo Pro").performClick()
        assertTrue(modelo.pro)
    }

    /** Rola a lista do painel até o texto e toca nele. */
    private fun naLista(texto: String) {
        tela.onNodeWithTag("lista").performScrollToNode(hasText(texto))
        tela.onNodeWithText(texto).performClick()
        tela.waitForIdle()
    }

    /** O cursor piscando nunca para: enquanto a janela de escrever está aberta o relógio anda à mão. */
    private fun escrever(abre: () -> Unit, texto: String, nome: String) {
        tela.waitForIdle()
        tela.mainClock.autoAdvance = false
        abre()
        repeat(10) { tela.mainClock.advanceTimeByFrame() }
        tela.onNodeWithTag("escrever").performTextInput(texto)
        repeat(10) { tela.mainClock.advanceTimeByFrame() }
        print(nome)
        tela.onNodeWithText("OK").performClick()
        repeat(10) { tela.mainClock.advanceTimeByFrame() }
        tela.mainClock.autoAdvance = true
        tela.waitForIdle()
    }

    private fun secao(i: Int) {
        val nome = Catalogo.secoes[i].first
        tela.onAllNodes(androidx.compose.ui.test.hasScrollToIndexAction())[0].performScrollToNode(hasText(nome))
        tela.onNodeWithText(nome).performClick()
        tela.waitForIdle()
    }

    @Test fun revelar() {
        val e = abrir()
        pro()
        espera { e.grafico != null }
        for (i in Catalogo.secoes.indices) { secao(i); print("pro-${i}") }
        secao(Catalogo.secoes.indexOfFirst { it.first == "Curva" })
        tela.onNodeWithTag("curva").performTouchInput { down(Offset(width * 0.3f, height * 0.7f)); moveBy(Offset(0f, 40f)); moveBy(Offset(0f, 40f)); up() }
        assertEquals("${e.estado.curvas}", 3, e.estado.curvas[0].size)
        assertTrue(e.estado.curvas[0][1].y < 0.28f)
        print("pro-curva")
        secao(Catalogo.secoes.indexOfFirst { it.first == "Gradação" })
        tela.onNodeWithTag("roda").performTouchInput { down(center); moveBy(Offset(-100f, 0f)); moveBy(Offset(-50f, 0f)); up() }
        assertTrue("${e.estado.valor("gs_h")} ${e.estado.valor("gs_s")}", e.estado.valor("gs_h") in 170f..190f && e.estado.valor("gs_s") > 40)
        print("pro-roda")
        tela.onNodeWithContentDescription("Desfazer").performClick()
        assertEquals(0f, e.estado.valor("gs_s"))
        assertEquals("a curva é outro passo", 3, e.estado.curvas[0].size)
        // o valor de fábrica de um controle que não começa em zero
        assertTrue(Catalogo.controlesPro.any { it.padrao != 0f && e.estado.valor(it.chave) == it.padrao })
        tela.onNodeWithContentDescription("Modo Pro").performClick()
        assertFalse(modelo.pro)
        print("pro-desligado")
    }

    @Test fun menuDeVidro() {
        abrir()
        tela.runOnUiThread { modelo.edicao!!.definir("contraste", 20f); modelo.edicao!!.soltar() }
        tela.onNodeWithContentDescription("Mais opções").performClick()
        tela.onNodeWithText("Salvar e compartilhar").assertExists()
        janelas("vidro-menu")
        tela.onNodeWithText("Salvar como…").performClick()
        tela.onNodeWithText("Formato").assertExists()
        janelas("vidro-janela")
    }

    /** Cada janela numa imagem: o menu e o diálogo ficam por cima da tela. */
    private fun janelas(nome: String) {
        val pasta = System.getProperty("estudio.prints").orEmpty()
        if (pasta.isEmpty()) return
        // o simulador só desenha a tela de trás quando alguém pede
        tela.waitForIdle()
        tela.onAllNodes(androidx.compose.ui.test.isRoot())[0].captureToImage()
        tela.waitForIdle()
        tela.onAllNodes(androidx.compose.ui.test.isRoot()).run { get(fetchSemanticsNodes().lastIndex) }.captureToImage()
        tela.waitForIdle()
        val v = android.view.inspector.WindowInspector.getGlobalWindowViews().last()
        val b = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888)
        val t = android.os.HandlerThread("copia").apply { start() }
        val r = java.util.concurrent.CompletableFuture<Int>()
        val s = v.javaClass.getMethod("getViewRootImpl").invoke(v).let { it.javaClass.getField("mSurface").get(it) as android.view.Surface }
        android.view.PixelCopy.request(s, b, { r.complete(it) }, android.os.Handler(t.looper))
        println("lista $nome ${v.width}x${v.height} ${r.get(10, TimeUnit.SECONDS)}")
        File(pasta, "$nome.png").outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test fun mascaras() {
        val e = abrir()
        pro()
        tela.onNodeWithContentDescription("Máscaras").performClick()
        print("mascaras-novas")
        naLista(Catalogo.tipos.first { it.chave == "assunto" }.nome)
        espera { e.procurando == null && e.estado.mascaras.size == 1 }
        assertTrue(e.estado.aberta!!.cheia)
        tela.runOnUiThread { e.definir("m:a_exposicao", 60f); e.soltar() }
        print("mascaras-assunto")
        naLista("Em vermelho")
        assertEquals(1, e.estado.mostrar)
        print("mascaras-vermelho")
        for ((k, t) in listOf("radial", "linear", "pincel").withIndex()) {
            tela.onNodeWithText("Nova").performClick()
            naLista(Catalogo.tipos.first { it.chave == t }.nome)
            assertEquals(k + 2, e.estado.mascaras.size)
            espera { e.vista == Motor.SEM_MOLDURA }
            if (t == "linear") {
                val p = e.estado.pegas[0]
                tela.onNodeWithTag("palco").performTouchInput {
                    val m = 8 * density
                    val k = minOf((width - 2 * m) / e.imagem!!.width, (height - 2 * m) / e.imagem!!.height)
                    val (w, h) = e.imagem!!.width * k to e.imagem!!.height * k
                    down(Offset((width - w) / 2 + p.x * w, (height - h) / 2 + p.y * h)); moveBy(Offset(0f, 30f)); moveBy(Offset(0f, 30f)); up()
                }
                assertTrue("${e.estado.pegas[0]} era $p", e.estado.pegas[0].y > p.y + 0.02f)
            }
            print("mascaras-$t")
        }
        assertFalse(e.estado.aberta!!.cheia)
        tela.onNodeWithTag("palco").performTouchInput { down(center); repeat(6) { moveBy(Offset(25f, 10f)) }; up() }
        assertTrue(e.estado.aberta!!.cheia)
        print("mascaras-pintada")
        naLista("Excluir")
        assertEquals(3, e.estado.mascaras.size)
        tela.onNodeWithContentDescription("Desfazer").performClick()
        assertEquals(4, e.estado.mascaras.size)
        // sair do modo Pro não deixa a tela numa ferramenta que o simples não tem
        tela.onNodeWithContentDescription("Modo Pro").performClick()
        assertEquals(Ferramenta.Ajustar, e.ferramenta)
        assertEquals("a edição fica", 4, e.estado.mascaras.size)
    }

    @Test fun molduraTextoECorte() {
        val e = abrir()
        pro()
        tela.onNodeWithContentDescription("Moldura").performClick()
        tela.onNodeWithText("Instantânea").performClick()
        assertTrue(e.estado.valor("m_tipo") > 0)
        tela.onNodeWithTag("lista").performScrollToNode(hasText("Texto"))
        escrever({ tela.onNodeWithText("Texto").performClick() }, "Verão", "moldura-escrever")
        val i = e.texto
        assertEquals("Verão", e.estado.textos[i].texto)
        print("moldura")
        espera { e.vista == Motor.EDITADA }
        val t = e.estado.textos[i]
        tela.onNodeWithTag("palco").performTouchInput {
            val m = 8 * density
            val k = minOf((width - 2 * m) / e.imagem!!.width, (height - 2 * m) / e.imagem!!.height)
            val (w, h) = e.imagem!!.width * k to e.imagem!!.height * k
            down(Offset((width - w) / 2 + t.x * w, (height - h) / 2 + t.y * h)); moveBy(Offset(0f, -40f)); moveBy(Offset(0f, -40f)); up()
        }
        assertTrue("${e.estado.textos[i].y} era ${t.y}", e.estado.textos[i].y < t.y - 0.03f)
        print("moldura-texto")
        tela.onNodeWithContentDescription("Cortar").performClick()
        espera { e.vista == Motor.SEM_MOLDURA }
        naLista("Virar")
        assertEquals(1f, e.estado.valor("espelho_v"))
        naLista("Nivelar sozinho")
        espera { e.procurando == null }
        print("pro-corte")
    }

    @Test fun presetDeUmaFotoParaOutra() {
        val e = abrir()
        tela.runOnUiThread { e.presets.forEach { e.tirarPreset(it) } }
        espera { e.presets.isEmpty() }
        tela.runOnUiThread { e.definir("contraste", 33f); e.definir("h_5", -40f); e.definir("espelho_v", 1f); e.soltar() }
        tela.onNodeWithContentDescription("Looks").performClick()
        tela.onNodeWithText("Meus presets").performClick()
        escrever({ tela.onNodeWithText("Guardar").performClick() }, "Praia fria", "preset-nome")
        espera { e.presets == listOf("Praia fria") && e.capasPresets.size == 1 }
        print("preset-guardado")
        val o = abrir("praia.jpg")
        espera { o.presets.size == 1 && o.procurando == null }
        tela.onNodeWithContentDescription("Looks").performClick()
        tela.waitForIdle()
        if (tela.onAllNodes(hasText("Praia fria")).fetchSemanticsNodes().isEmpty()) tela.onNodeWithText("Meus presets").performClick()
        tela.onNodeWithText("Praia fria").performClick()
        espera { o.procurando == null && o.estado.valor("contraste") == 33f }
        assertEquals(-40f, o.estado.valor("h_5"))
        assertEquals("virar a foto não vai junto", 0f, o.estado.valor("espelho_v"))
        print("preset-aplicado")
        tela.onNodeWithText("Excluir").performClick()
        tela.onNodeWithText("Excluir preset").performClick()
        espera { o.presets.isEmpty() }
    }
}
