// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package com.estudio.yrrc

import android.graphics.Bitmap
import android.net.Uri
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import androidx.lifecycle.ViewModelProvider
import androidx.media3.common.audio.AudioProcessor
import androidx.window.layout.FoldingFeature
import androidx.window.testing.layout.FoldingFeature
import androidx.window.testing.layout.TestWindowLayoutInfo
import androidx.window.testing.layout.WindowLayoutInfoPublisherRule
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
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
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.TimeUnit

/** O editor de vídeo com o motor de verdade. O tocador e o exportador dependem dos codecs do aparelho e não rodam aqui. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "pt-rBR-w411dp-h891dp-night-xhdpi")
class VideoTest {
    @get:Rule(order = 0) val janela = WindowLayoutInfoPublisherRule()
    @get:Rule(order = 1) val tela = createAndroidComposeRule<MainActivity>()
    private val modelo get() = ViewModelProvider(tela.activity)[Modelo::class.java]

    @org.junit.Before fun semTocador() { EdicaoVideo.comTocador = false }

    private fun espera(c: () -> Boolean) = tela.waitUntil(20_000) { ShadowLooper.idleMainLooper(20, TimeUnit.MILLISECONDS); acordar(); c() }

    private fun foto(nome: String, cor: Int): Uri {
        val fotos = System.getProperty("estudio.fotos").orEmpty()
        if (fotos.isNotEmpty() && File(fotos, "torre.jpg").exists() && nome == "um") return Uri.fromFile(File(fotos, "torre.jpg"))
        return Uri.fromFile(File(tela.activity.cacheDir, "$nome.png").apply {
            outputStream().use { Bitmap.createBitmap(640, 360, Bitmap.Config.ARGB_8888).apply { eraseColor(cor) }.compress(Bitmap.CompressFormat.PNG, 100, it) }
        })
    }

    /** Duas fotos, um clipe de vídeo de 10 s, uma música e um texto. */
    private fun abrir(): EdicaoVideo {
        val fotos = listOf(foto("um", 0xFF6688AA.toInt()), foto("dois", 0xFFAA7744.toInt()))
        tela.runOnUiThread { modelo.novoVideo(fotos) }
        espera { modelo.video?.filme?.clipes?.size == 2 }
        val e = modelo.video!!
        val video = JSONObject().put("tipo", "video").put("origem", "file:///nao/existe.mp4").put("nome", "Praia").put("total", 10 * SEGUNDO).put("largura", 1920).put("altura", 1080).put("tem_som", true).put("quadros", 30.0)
        tela.runOnUiThread {
            e.fazer(acao("acrescentar", "clipes" to JSONArray().put(video)))
            e.fazer(acao("acrescentar_som", "som" to JSONObject().put("origem", "file:///nao/musica.mp3").put("nome", "Música").put("total", 60 * SEGUNDO).put("inicio", SEGUNDO)))
            e.fazer(acao("acrescentar_texto", "texto" to JSONObject().put("texto", "Férias").put("inicio", 0)))
            e.escolher(0)
            e.ir(2 * SEGUNDO)
        }
        tela.waitForIdle()
        return e
    }

    private fun print(nome: String) {
        val pasta = System.getProperty("estudio.prints").orEmpty()
        if (pasta.isEmpty()) return
        Thread.sleep(300)
        ShadowLooper.idleMainLooper(300, TimeUnit.MILLISECONDS)
        tela.waitForIdle()
        File(pasta, "video-$nome.png").outputStream().use { tela.onRoot().captureToImage().asAndroidBitmap().compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test fun editaPelaTela() {
        val e = abrir()
        print("solto")
        assertEquals(3, e.filme.clipes.size)
        // dividir, escolher, apagar e desfazer
        tela.onNodeWithText("Dividir").performClick()
        assertEquals(4, e.filme.clipes.size)
        assertEquals(2 * SEGUNDO, e.filme.clipes[1].inicio)
        tela.onNodeWithText("Apagar").performScrollTo().performClick()
        assertEquals(3, e.filme.clipes.size)
        tela.onNodeWithContentDescription("Desfazer").performClick()
        assertEquals(4, e.filme.clipes.size)
        tela.onNodeWithContentDescription("Desfazer").performClick()
        assertEquals(3, e.filme.clipes.size)

        // aparar pela ponta é um passo só de desfazer
        val clipe = e.filme.clipes[0]
        tela.runOnUiThread { e.escolher(clipe.id) }
        tela.onNodeWithContentDescription("Aparar o fim").performTouchInput { down(center); repeat(10) { moveBy(Offset(-10f, 0f)) }; up() }
        assertTrue("fim ${e.filme.clipes[0].fim} de ${clipe.fim}", e.filme.clipes[0].fim < clipe.fim)
        assertEquals("sem buraco na fila", e.filme.clipes[0].fim, e.filme.clipes[1].inicio)
        print("clipe")
        tela.onNodeWithContentDescription("Desfazer").performClick()
        assertEquals(clipe.fim, e.filme.clipes[0].fim)

        // velocidade, cor e volume do vídeo
        val v = e.filme.clipes[2]
        tela.runOnUiThread { e.ir(v.inicio + SEGUNDO); e.escolher(v.id) }
        tela.onNodeWithText("Velocidade").performClick()
        print("velocidade")
        tela.onNodeWithText("2×").performClick()
        assertEquals(5 * SEGUNDO, e.filme.clipes[2].let { it.fim - it.inicio })
        tela.onNodeWithText("Pronto").performClick()
        tela.onNodeWithText("Cor").performScrollTo().performClick()
        tela.onNodeWithContentDescription("Nitidez").assertDoesNotExist()
        print("cor")
        tela.runOnUiThread { e.fazer(acao("cor", "id" to v.id, "chave" to "exposicao", "valor" to 40.0)) }
        assertEquals(40f, e.filme.clipes[2].valor("exposicao"))
        tela.onNodeWithText("Pronto").performClick()

        // texto
        tela.runOnUiThread { e.escolher(0); e.ir(SEGUNDO) }
        tela.onNodeWithText("Texto").performClick()
        assertEquals(2, e.filme.textos.size)
        print("texto")
    }

    @Test fun fechaEReabre() {
        val e = abrir()
        val (id, json) = e.id to e.filme.json
        tela.runOnUiThread { modelo.voltar() }
        espera { modelo.video == null && modelo.filmes.any { it.id == id } }
        print("inicio")
        tela.runOnUiThread { modelo.abrirVideo(id) }
        espera { modelo.video != null }
        assertEquals(JSONObject(json).toString(), JSONObject(modelo.video!!.filme.json).toString())
        tela.runOnUiThread { modelo.voltar(); modelo.tirarFilme(id) }
        espera { modelo.filmes.none { it.id == id } }
    }

    @Test fun montagemDoMedia3() {
        val e = abrir()
        val f0 = e.filme
        tela.runOnUiThread {
            e.fazer(acao("velocidade", "id" to f0.clipes[2].id, "valor" to 2.0))
            e.fazer(acao("passagem", "id" to f0.clipes[1].id, "valor" to SEGUNDO))
            e.fazer(acao("volume", "id" to f0.sons[0].id, "valor" to 50.0))
        }
        val f = e.filme
        val c = montar(f, 720) { Uri.parse("file:///foto.jpg") }
        assertEquals(2, c.sequences.size)
        assertEquals(3, c.sequences[0].editedMediaItems.size)
        // o Media3 e o motor têm que contar o mesmo tempo
        assertEquals(f.duracao / 1e6, c.sequences[0].editedMediaItems.sumOf { it.presentationDurationUs } / 1e6, 0.01)
        assertTrue("a música passa do fim", c.sequences[1].editedMediaItems.sumOf { it.presentationDurationUs } <= f.duracao + 1000)
        // no corte com passagem a imagem está preta; longe dele, inteira
        val p = Escurece(f)
        assertEquals(0f, p.luz(f.clipes[1].inicio), 0.02f)
        assertEquals(1f, p.luz(f.clipes[0].inicio), 0.01f)
        assertEquals(1f, p.luz(f.clipes[2].inicio + SEGUNDO), 0.01f)
    }

    @Test fun corIgualADoMotor() {
        val e = abrir()
        assertNull(cubo(e.filme.clipes[2].cor))
        val id = e.filme.clipes[2].id
        // esquentar tem que subir o vermelho e baixar o azul do cinza
        tela.runOnUiThread { e.fazer(acao("cor", "id" to id, "chave" to "temperatura", "valor" to 60.0)) }
        val m = cubo(e.filme.clipes[2].cor)!![16][16][16]
        assertTrue("%08x".format(m), (m shr 16 and 255) > (m and 255) + 10)
        // a prévia ao vivo usa a mesma tabela, sem mexer nos pontos exatos dela
        val t = cubo(e.filme.clipes[2].cor)!!
        assertEquals(listOf(t[0][0][0], t[32][32][32]), colorir(intArrayOf(0xFF000000.toInt(), -1), t).toList())
        val foto = e.filme.clipes[0].id
        tela.runOnUiThread { e.escolher(foto); e.arrastarCor(foto, acao("cor", "id" to foto, "chave" to "saturacao", "valor" to -100.0)) }
        espera { e.amostra != null }
        val b = e.amostra!!.asAndroidBitmap()
        val c = b.getPixel(b.width / 2, b.height / 3)
        assertTrue("cinza %08x".format(c), kotlin.math.abs((c shr 16 and 255) - (c and 255)) < 12)
        print("cor-ao-vivo")
        tela.runOnUiThread { e.soltarCor() }
    }

    @Test fun volumeNaoEstala() {
        val g = Ganho(2f, SEGUNDO, SEGUNDO, 4 * SEGUNDO)
        assertEquals(0f, g.fator(0)); assertEquals(1f, g.fator(SEGUNDO / 2)); assertEquals(2f, g.fator(2 * SEGUNDO)); assertEquals(1f, g.fator(7 * SEGUNDO / 2)); assertEquals(0f, g.fator(4 * SEGUNDO))
        g.configure(AudioProcessor.AudioFormat(1000, 1, androidx.media3.common.C.ENCODING_PCM_16BIT))
        g.flush(AudioProcessor.StreamMetadata(2 * SEGUNDO))
        g.queueInput(ByteBuffer.allocateDirect(4).order(ByteOrder.nativeOrder()).putShort(20000).putShort(-20000).flip() as ByteBuffer)
        val b = g.output
        assertEquals(32767, b.getShort().toInt())
        assertEquals(-32768, b.getShort().toInt())
    }

    // ---- telas grandes ----

    /** Nada sai da tela nem cobre a imagem, com e sem painel aberto. */
    private fun tudoCabe(e: EdicaoVideo, nome: String) {
        val inteira = tela.onRoot().getBoundsInRoot()
        for (painel in listOf(false, true)) {
            tela.runOnUiThread { e.escolher(if (painel) e.filme.clipes[1].id else 0) }
            if (painel) tela.onNodeWithText("Cor").performScrollTo().performClick()
            tela.waitForIdle()
            val v = tela.onNodeWithTag("palco").getBoundsInRoot()
            assertTrue("$nome: vídeo ${v.width} x ${v.height}", v.width >= 280.dp && v.height >= 180.dp)
            for (b in listOf(tela.onNodeWithText("Exportar"), tela.onNodeWithContentDescription("Voltar"), tela.onNodeWithContentDescription("Tocar"), tela.onNodeWithContentDescription("Tela cheia")) + if (painel) listOf(tela.onNodeWithText("Pronto")) else listOf(tela.onNodeWithTag("linha"), tela.onNodeWithText("Dividir"))) {
                val r = b.getBoundsInRoot()
                assertTrue("$nome: $r fora de $inteira", r.left >= inteira.left && r.right <= inteira.right && r.top >= inteira.top && r.bottom <= inteira.bottom && r.height > 0.dp)
                assertTrue("$nome: $r em cima do vídeo $v", r.right <= v.left || r.left >= v.right || r.bottom <= v.top || r.top >= v.bottom)
            }
            print(if (painel) "$nome-cor" else nome)
        }
    }

    @Test fun celular() = tudoCabe(abrir(), "celular")

    @Config(qualifiers = "pt-rBR-w1280dp-h800dp-land-night-hdpi")
    @Test fun tabletDeitado() = tudoCabe(abrir(), "tablet")

    @Config(qualifiers = "pt-rBR-w800dp-h1280dp-port-night-hdpi")
    @Test fun tabletEmPe() = tudoCabe(abrir(), "tabletpe")

    @Config(qualifiers = "pt-rBR-w891dp-h411dp-land-night-xhdpi")
    @Test fun celularDeitado() = tudoCabe(abrir(), "deitado")

    private fun dobrando(vertical: Boolean, nome: String) {
        val e = abrir()
        for (meio in listOf(false, true)) {
            tela.runOnUiThread {
                janela.overrideWindowLayoutInfo(TestWindowLayoutInfo(listOf(FoldingFeature(
                    activity = tela.activity, state = if (meio) FoldingFeature.State.HALF_OPENED else FoldingFeature.State.FLAT,
                    orientation = if (vertical) FoldingFeature.Orientation.VERTICAL else FoldingFeature.Orientation.HORIZONTAL,
                ))))
            }
            tudoCabe(e, "$nome-${if (meio) "meio" else "aberto"}")
        }
        val v = tela.onNodeWithTag("palco").getBoundsInRoot()
        val inteira = tela.onRoot().getBoundsInRoot()
        assertTrue("o vídeo passa da dobra: $v", if (vertical) v.right <= inteira.width / 2 + 1.dp else v.bottom <= inteira.height / 2 + 1.dp)
        assertSame(e, modelo.video)
    }

    @Config(qualifiers = "pt-rBR-w673dp-h841dp-port-night-xhdpi")
    @Test fun dobravelLivro() = dobrando(true, "livro")

    @Config(qualifiers = "pt-rBR-w841dp-h673dp-land-night-xhdpi")
    @Test fun dobravelMesa() = dobrando(false, "mesa")

    @Config(qualifiers = "pt-rBR-w412dp-h960dp-port-night-xhdpi")
    @Test fun flip() = dobrando(false, "flip")
}
