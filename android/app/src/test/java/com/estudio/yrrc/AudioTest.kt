// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import android.graphics.Bitmap
import android.net.Uri
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.click
import androidx.compose.ui.test.isDialog
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTouchInput
import androidx.lifecycle.ViewModelProvider
import androidx.window.layout.FoldingFeature
import androidx.window.testing.layout.FoldingFeature
import androidx.window.testing.layout.TestWindowLayoutInfo
import androidx.window.testing.layout.WindowLayoutInfoPublisherRule
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowLooper
import java.io.File
import java.io.FileInputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.file.Files
import java.util.concurrent.TimeUnit
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.sin

/** O editor de áudio com o motor de verdade. O alto-falante e o microfone dependem do aparelho e não rodam aqui. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "pt-rBR-w411dp-h891dp-night-xhdpi")
class AudioTest {
    @get:Rule(order = 0) val janela = WindowLayoutInfoPublisherRule()
    @get:Rule(order = 1) val tela = createAndroidComposeRule<MainActivity>()
    private val modelo get() = ViewModelProvider(tela.activity)[Modelo::class.java]

    @org.junit.Before fun arquivosDeVerdade() {
        org.robolectric.shadows.ShadowAudioRecord.setSource(Ouvido())
        EdicaoVideo.comTocador = false
        EdicaoAudio.abrirArquivo = { u ->
            val c = File(u.path!!)
            abertos += FileInputStream(c)
            File("/proc/self/fd").listFiles()!!.filter { runCatching { Files.readSymbolicLink(it.toPath()).toString() == c.canonicalPath }.getOrDefault(false) }.maxOf { it.name.toInt() }
        }
    }

    private fun espera(c: () -> Boolean) = tela.waitUntil(20_000) { ShadowLooper.idleMainLooper(20, TimeUnit.MILLISECONDS); acordar(); c() }

    private fun wav(nome: String, segundos: Int, som: (Double) -> Double): Uri {
        val n = segundos * 24_000
        val b = ByteBuffer.allocate(44 + n * 2).order(ByteOrder.LITTLE_ENDIAN)
        b.put("RIFF".toByteArray()).putInt(36 + n * 2).put("WAVEfmt ".toByteArray()).putInt(16).putShort(1).putShort(1).putInt(24_000).putInt(48_000).putShort(2).putShort(16).put("data".toByteArray()).putInt(n * 2)
        for (i in 0 until n) b.putShort((som(i / 24_000.0) * 32_000).toInt().toShort())
        return Uri.fromFile(File(tela.activity.cacheDir, "$nome.wav").apply { writeBytes(b.array()) })
    }

    private fun voz(t: Double) = sin(2 * PI * 180 * t) * (sin(t * 2.3) * sin(t * 0.9 + 1)).coerceAtLeast(0.02) * (0.6 + 0.4 * sin(t * 17)) * 0.9 + sin(t * 91_234.7) * 0.01
    private fun musica(t: Double) = (sin(2 * PI * 110 * t) + sin(2 * PI * 331 * t) * 0.6) * (0.3 + 0.5 * exp(-(t % 1) * 3)) * 0.5
    private fun chuva(t: Double) = sin(t * 77_777.7) * 0.18

    private fun abrir(): EdicaoAudio {
        val l = listOf(wav("Voz", 40, ::voz), wav("Música", 60, ::musica), wav("Chuva", 20, ::chuva))
        tela.runOnUiThread { modelo.novoAudio(l) }
        espera { modelo.audio?.mesa?.faixas?.size == 3 && modelo.audio?.trabalho == null && modelo.ocupado == null }
        val e = modelo.audio!!
        tela.runOnUiThread {
            val (v, m, c) = e.mesa.faixas
            e.fazer(acao("mover", "id" to v.pedacos[0].id, "faixa" to v.id, "inicio" to 3 * TAXA))
            e.fazer(acao("mover", "id" to c.pedacos[0].id, "faixa" to c.id, "inicio" to 25 * TAXA))
            e.fazer(acao("ganho_faixa", "id" to m.id, "valor" to -14.0))
            e.fazer(acao("ganho_faixa", "id" to c.id, "valor" to -20.0))
            e.largar()
            e.ir(TAXA * 85 / 4)
        }
        tela.waitForIdle()
        return e
    }

    private fun print(nome: String, janela: Boolean = false) {
        val pasta = System.getProperty("estudio.prints").orEmpty()
        if (pasta.isEmpty()) return
        repeat(4) { Thread.sleep(150); ShadowLooper.idleMainLooper(300, TimeUnit.MILLISECONDS); acordar(); tela.waitForIdle() }
        // a onda só é pedida quando a tela é desenhada, e aqui isso só acontece na foto
        tela.onAllNodes(androidx.compose.ui.test.isRoot()).onFirst().captureToImage()
        repeat(4) { Thread.sleep(80); tela.mainClock.advanceTimeBy(200); ShadowLooper.idleMainLooper(300, TimeUnit.MILLISECONDS); acordar(); tela.waitForIdle() }
        val no = if (janela) tela.onNode(isDialog()) else tela.onAllNodes(androidx.compose.ui.test.isRoot()).onFirst()
        File(pasta, "audio-$nome.png").outputStream().use { no.captureToImage().asAndroidBitmap().compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test fun editaPelaTela() {
        val e = abrir()
        print("solto")
        val f = e.mesa.faixas[0]
        // tocar no som escolhe; dividir e apagar
        tela.onNodeWithContentDescription("Som da faixa Voz").performTouchInput { click(center) }
        assertEquals(f.pedacos[0].id, e.pedaco)
        print("escolhido")
        tela.onNodeWithText("Dividir").performClick()
        assertEquals(2, e.mesa.faixas[0].pedacos.size)
        tela.onNodeWithText("Apagar").performScrollTo().performClick()
        assertEquals(1, e.mesa.faixas[0].pedacos.size)
        repeat(2) { tela.onNodeWithContentDescription("Desfazer").performClick() }
        assertEquals(f.pedacos[0].fim, e.mesa.faixas[0].pedacos.last().fim)

        // segurar e arrastar marca um trecho
        tela.onNodeWithContentDescription("Som da faixa Voz").performTouchInput { down(centerLeft + Offset(width * 0.4f, 0f)); advanceEventTime(700); repeat(10) { moveBy(Offset(width * 0.02f, 0f)) }; up() }
        assertNotNull(e.trecho)
        val (de, ate) = e.trecho!!
        assertTrue("${de / TAXA} a ${ate / TAXA}", abs((ate - de) / TAXA.toFloat() - 0.2f * e.vista / TAXA) < 1.5f)
        print("trecho")
        tela.onNodeWithText("Cortar").performClick()
        assertEquals(43 * TAXA - (ate - de), e.mesa.faixas[0].pedacos.last().fim)
        assertNull(e.trecho)
        tela.onNodeWithText("Colar").performScrollTo().performClick()
        assertEquals(43 * TAXA, e.mesa.faixas[0].pedacos.last().fim)
        repeat(2) { tela.onNodeWithContentDescription("Desfazer").performClick() }

        // aparar é um passo só
        tela.runOnUiThread { e.escolherPedaco(e.mesa.faixas[0].pedacos[0].id) }
        tela.onNodeWithContentDescription("Aparar o começo").performTouchInput { down(center); repeat(10) { moveBy(Offset(8f, 0f)) }; up() }
        assertTrue(e.mesa.faixas[0].pedacos[0].inicio > 3 * TAXA)
        tela.onNodeWithContentDescription("Desfazer").performClick()
        assertEquals(3 * TAXA, e.mesa.faixas[0].pedacos[0].inicio)

        tela.onNodeWithContentDescription("Tocar só Voz").performClick()
        assertTrue(e.mesa.faixas[0].toca && !e.mesa.faixas[1].toca)
        tela.onNodeWithContentDescription("Tocar todas as faixas").performClick()
        tela.runOnUiThread { e.escolherPedaco(e.mesa.faixas[0].pedacos[0].id) }
        tela.onNodeWithText("Fade").performClick()
        tela.runOnUiThread { e.fazer(acao("fade", "ids" to org.json.JSONArray(listOf(e.pedaco)), "sobe" to 4 * TAXA, "desce" to 2 * TAXA)) }
        print("fade")
        tela.onNodeWithText("Pronto").performClick()
        tela.onNodeWithText("Exportar").performClick()
        print("exportar", true)
    }

    @Test fun efeitos() {
        val e = abrir()
        tela.runOnUiThread { e.marcar(e.mesa.faixas[0].id, 11 * TAXA, 13 * TAXA) }
        tela.onNodeWithText("Efeitos").performScrollTo().performClick()
        print("folha", true)
        tela.onNodeWithText("Faixa inteira").performClick()
        tela.onNodeWithText("Tirar ruído").performClick()
        assertEquals("ruido", e.efeito?.tipo?.chave)
        tela.onNodeWithText("Usar o trecho marcado como amostra").performScrollTo().performClick()
        assertTrue(e.efeito!!.amostra)
        print("ruido")
        tela.onNodeWithText("Aplicar").performClick()
        assertNull(e.aberto)
        assertEquals(1, e.mesa.faixas[0].efeitos.size)
        // o equalizador, cancelado, não deixa nada
        tela.runOnUiThread { e.porEfeito(CatalogoSom.efeito("equalizador"), true, false) }
        tela.onNodeWithText("Voz clara").performScrollTo().performClick()
        assertEquals(1, e.efeito!!.curva)
        print("eq")
        tela.onNodeWithText("Cancelar").performClick()
        assertEquals(1, e.mesa.faixas[0].efeitos.size)
        // tudo o que foi feito na tela do efeito é um passo
        tela.onNodeWithContentDescription("Desfazer").performClick()
        assertEquals(0, e.mesa.faixas[0].efeitos.size)
        // só no trecho: a faixa é cortada nas pontas dele
        tela.runOnUiThread { e.marcar(e.mesa.faixas[0].id, 11 * TAXA, 13 * TAXA); e.porEfeito(CatalogoSom.efeito("eco"), false, false); e.fecharEfeito(true) }
        assertEquals(listOf(0, 1, 0), e.mesa.faixas[0].pedacos.map { it.efeitos.size })
    }

    @Test fun guardaReabreEExporta() {
        val e = abrir()
        val id = e.id
        tela.runOnUiThread { e.exportar(CatalogoSom.formatos[2], """{"formato":"wav","qualidade":16}""") {} }
        espera { e.trabalho == null }
        tela.runOnUiThread { modelo.voltar() }
        espera { modelo.audio == null && modelo.mesas.any { it.id == id } }
        assertTrue(modelo.mesas[0].capa.any { it.first > 40 })
        print("inicio")
        tela.runOnUiThread { modelo.abrirAudio(id) }
        espera { modelo.audio != null && modelo.ocupado == null }
        assertEquals(3, modelo.audio!!.mesa.faixas.size)
        assertEquals(-14f, modelo.audio!!.mesa.faixas[1].ganho)
        tela.runOnUiThread { modelo.voltar() }
        espera { modelo.audio == null }
        tela.runOnUiThread { modelo.tirarMesa(id) }
        espera { modelo.mesas.none { it.id == id } }
        // sem nada dentro, o projeto não fica
        tela.runOnUiThread { modelo.novoAudio(emptyList()) }
        espera { modelo.audio != null && modelo.ocupado == null }
        val vazio = modelo.audio!!.id
        print("vazio")
        tela.runOnUiThread { modelo.voltar() }
        espera { modelo.audio == null && !File(tela.activity.filesDir, "mesas/$vazio").exists() }
    }

    @Test fun vaiEVoltaDoVideo() {
        tela.runOnUiThread { modelo.novoVideo(listOf(Uri.fromFile(File(tela.activity.cacheDir, "a.png").apply { outputStream().use { Bitmap.createBitmap(64, 36, Bitmap.Config.ARGB_8888).compress(Bitmap.CompressFormat.PNG, 100, it) } }))) }
        espera { modelo.video?.filme?.clipes?.size == 1 && modelo.ocupado == null }
        val v = modelo.video!!
        val origem = wav("Fala", 10, ::voz).toString()
        tela.runOnUiThread { v.fazer(acao("acrescentar_som", "som" to JSONObject().put("origem", origem).put("nome", "Fala").put("total", 10 * SEGUNDO).put("entrada", 2 * SEGUNDO).put("saida", 7 * SEGUNDO).put("inicio", SEGUNDO))) }
        tela.onNodeWithText("Editar no áudio").performScrollTo().performClick()
        espera { modelo.audio?.mesa?.duracao == 5 * TAXA && modelo.ocupado == null }
        val a = modelo.audio!!
        assertEquals(2 * TAXA, a.mesa.faixas[0].pedacos[0].entrada)
        tela.runOnUiThread { a.marcar(a.mesa.faixas[0].id, TAXA, 2 * TAXA); a.noTrecho("cortar") }
        print("do-video")
        tela.onNodeWithText("Pronto").performClick()
        espera { modelo.audio == null }
        val s = v.filme.sons.single()
        assertEquals(4 * SEGUNDO, s.total)
        assertTrue(File(Uri.parse(s.origem).path!!).exists())
        assertEquals(SEGUNDO, s.inicio)
        // de novo: volta ao mesmo projeto
        tela.runOnUiThread { modelo.levarAoAudio(s) }
        espera { modelo.audio != null && modelo.ocupado == null }
        assertEquals(a.id, modelo.audio!!.id)
        assertEquals(2, modelo.audio!!.mesa.faixas[0].pedacos.size)
    }

    @Test @Config(qualifiers = "pt-rBR-w1280dp-h800dp-land-night-hdpi") fun tablet() {
        val e = abrir()
        tela.runOnUiThread { e.escolherPedaco(e.mesa.faixas[0].pedacos[0].id); for (c in listOf("ruido", "compressor", "sala", "equalizador")) e.porEfeito(CatalogoSom.efeito(c), true, true); e.curvaPronta(1); e.ligarEfeito(Alvo(e.faixa), e.mesa.faixas[0].efeitos[2].id, false) }
        print("tablet")
        tela.onNodeWithText("Pôr efeito").performClick()
        print("tablet-folha", true)
    }

    @Test @Config(qualifiers = "pt-rBR-w800dp-h1280dp-port-night-hdpi") fun tabletEmPe() { abrir(); print("tablet-pe") }

    @Test @Config(qualifiers = "pt-rBR-w891dp-h411dp-land-night-xhdpi") fun deitado() {
        val e = abrir()
        print("deitado")
        tela.runOnUiThread { e.porEfeito(CatalogoSom.efeito("equalizador"), true, false) }
        print("deitado-eq")
    }

    @Test @Config(qualifiers = "pt-rBR-w841dp-h673dp-land-night-xhdpi") fun livro() {
        val e = abrir()
        dobrar(FoldingFeature.Orientation.VERTICAL)
        print("livro")
        tela.onNodeWithText("Pôr efeito").assertExists()
        tela.runOnUiThread { e.porEfeito(CatalogoSom.efeito("equalizador"), true, false) }
        print("livro-eq")
    }

    @Test @Config(qualifiers = "pt-rBR-w412dp-h960dp-port-night-xhdpi") fun flip() {
        val e = abrir()
        dobrar(FoldingFeature.Orientation.HORIZONTAL)
        print("flip")
        tela.runOnUiThread { e.gravar() }
        espera { (e.gravando?.onda?.size ?: 0) > 40 }
        print("flip-gravar")
    }

    private fun dobrar(para: FoldingFeature.Orientation) = tela.runOnUiThread {
        janela.overrideWindowLayoutInfo(TestWindowLayoutInfo(listOf(FoldingFeature(tela.activity, state = FoldingFeature.State.HALF_OPENED, orientation = para))))
    }

    @Test fun grava() {
        tela.runOnUiThread { modelo.novoAudio(emptyList()) }
        espera { modelo.audio != null && modelo.ocupado == null }
        val e = modelo.audio!!
        tela.runOnUiThread { e.gravar() }
        espera { (e.gravando?.onda?.size ?: 0) > 200 }
        print("gravar")
        tela.onNodeWithContentDescription("Pausar").performClick()
        assertTrue(e.gravando!!.pausada)
        tela.onNodeWithContentDescription("Continuar").performClick()
        tela.onNodeWithContentDescription("Terminar").performClick()
        espera { e.gravando == null && e.trabalho == null && e.mesa.faixas.size == 1 }
        assertTrue(e.mesa.duracao > TAXA)
        // a tela de voltar guarda, não joga fora
        tela.runOnUiThread { e.gravar() }
        espera { (e.gravando?.duracao ?: 0) > TAXA / 2 }
        tela.activityRule.scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
        espera { e.gravando == null && e.trabalho == null && e.mesa.faixas.size == 2 }
    }

    /** Um microfone que ouve um tom subindo e descendo, no tempo certo. */
    private class Ouvido : org.robolectric.shadows.ShadowAudioRecord.AudioRecordSource {
        private var n = 0
        override fun readInFloatArray(a: FloatArray, de: Int, t: Int, espera: Boolean): Int {
            Thread.sleep(5)
            for (i in 0 until t) { a[de + i] = (sin(n * 0.05) * abs(sin(n / 20_000.0)) * 0.7).toFloat(); n++ }
            return t
        }
    }

    private companion object { val abertos = ArrayList<FileInputStream>() }
}
