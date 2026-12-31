// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
@file:androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)

package com.estudio.yrrc

import android.app.Application
import android.content.ContentValues
import android.graphics.Bitmap
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.provider.MediaStore
import android.util.LruCache
import android.view.SurfaceView
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MimeTypes
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.transformer.Composition
import androidx.media3.transformer.CompositionPlayer
import androidx.media3.transformer.ExportException
import androidx.media3.transformer.ExportResult
import androidx.media3.transformer.ProgressHolder
import androidx.media3.transformer.Transformer
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File
import java.security.MessageDigest
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

/** Um projeto de vídeo aberto: a montagem no motor, o tocador e o que a tela mostra. */
class EdicaoVideo(
    private val app: Application, val id: String, val nome: String, json: String,
    private val escopo: CoroutineScope, private val aviso: (String) -> Unit, private val mudou: () -> Unit,
) {
    private val n = Motor.filmeAbrir(json)
    var filme by mutableStateOf(Filme(Motor.filmeEstado(n))); private set
    var escolhido by mutableLongStateOf(0L); private set
    /** Onde a agulha está, em microssegundos. */
    var pos by mutableLongStateOf(0L); private set
    var tocando by mutableStateOf(false); private set
    var progresso by mutableFloatStateOf(-1f); private set

    private var tocador: CompositionPlayer? = null
    private var tela: SurfaceView? = null
    private val montagens = Channel<Unit>(Channel.CONFLATED)
    private var relogio: Job? = null
    private var exportacao: Job? = null
    private var mostrado = ""
    /** Falso com o app escondido, exportando ou fechado: aí não pode nascer um tocador novo. */
    private var podeTocar = true

    val item get() = filme.item(escolhido)

    init {
        escopo.launch {
            for (x in montagens) { remontar(); delay(120) }
        }
        montagens.trySend(Unit)
    }

    // ---- edição ----

    fun fazer(a: String) {
        runCatching { Motor.filmeFazer(n, a) }.onFailure { aviso(it.message ?: "Não deu para fazer isso") }.onSuccess { if (it != 0L) escolhido = it }
        ler()
    }

    /** Enquanto o dedo arrasta: cada passo parte de como o filme estava. Ao soltar, [soltar]. */
    fun arrastar(a: String, tocar: Boolean = false) {
        runCatching { Motor.filmeArrastar(n, a) }.onFailure { aviso(it.message ?: "Não deu para fazer isso") }
        ler(guardar = false, montar = tocar)
    }

    fun soltar() { Motor.filmeHistorico(n, 0); ler() }
    fun desfazer() { Motor.filmeHistorico(n, 1); ler() }
    fun refazer() { Motor.filmeHistorico(n, 2); ler() }
    fun ima(t: Long, id: Long, alcance: Long): Long? = Motor.filmeIma(n, t, id, alcance).takeIf { it >= 0 }

    private fun ler(guardar: Boolean = true, montar: Boolean = true) {
        filme = Filme(Motor.filmeEstado(n))
        if (filme.item(escolhido) == null) escolhido = 0
        if (pos > filme.duracao) pos = filme.duracao
        if (montar) montagens.trySend(Unit)
        if (guardar) mudou()
    }

    fun escolher(id: Long) { escolhido = id }

    /** O item que a tesoura corta: o escolhido, se estiver embaixo da agulha; senão, o clipe da fila. */
    fun dividir() = fazer(acao("dividir", "id" to item?.takeIf { it.inicio < pos && pos < it.fim }?.id, "em" to pos))

    // ---- arquivos ----

    fun acrescentar(uris: List<Uri>) {
        escopo.launch {
            val clipes = JSONArray()
            for (u in uris) {
                withContext(Dispatchers.IO) { runCatching { examinar(u) } }.onSuccess { clipes.put(it) }.onFailure { aviso(it.message ?: "Não deu para abrir esse arquivo") }
            }
            if (clipes.length() == 0) return@launch
            val i = filme.clipes.indexOfFirst { it.id == escolhido }
            fazer(acao("acrescentar", "clipes" to clipes, "indice" to if (i < 0) null else i + 1))
        }
    }

    fun acrescentarSom(u: Uri) {
        escopo.launch {
            withContext(Dispatchers.IO) {
                runCatching {
                    ler(u) { r ->
                        check(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_HAS_AUDIO) != null) { "Esse arquivo não tem som" }
                        JSONObject().put("origem", u.toString()).put("nome", nomeDe(app, u, "Som")).put("total", duracaoDe(r))
                            .put("inicio", if (pos < filme.duracao) pos else 0)
                    }
                }
            }.onSuccess { fazer(acao("acrescentar_som", "som" to it)) }.onFailure { aviso((it as? IllegalStateException)?.message ?: "Não deu para abrir esse som") }
        }
    }

    private fun <T> ler(u: Uri, f: (MediaMetadataRetriever) -> T): T {
        val r = MediaMetadataRetriever()
        try { r.setDataSource(app, u); return f(r) } finally { r.release() }
    }

    private fun duracaoDe(r: MediaMetadataRetriever) = (r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull() ?: 0) * 1000

    private fun examinar(u: Uri): JSONObject {
        val j = JSONObject().put("origem", u.toString()).put("nome", nomeDe(app, u, "Clipe"))
        val tipo = app.contentResolver.getType(u).orEmpty()
        if (tipo.startsWith("image/") || (tipo.isEmpty() && u.lastPathSegment.orEmpty().substringAfterLast('.').lowercase() in FOTOS)) {
            val b = app.contentResolver.openInputStream(u)?.use { it.readBytes() } ?: error("Não achei essa foto")
            val f = Motor.abrir(b, 256, "")
            try { return Estado(Motor.estado(f)).let { j.put("tipo", "foto").put("largura", it.largura).put("altura", it.altura) } } finally { Motor.fechar(f) }
        }
        return ler(u) { r ->
            fun num(k: Int) = r.extractMetadata(k)?.toDoubleOrNull() ?: 0.0
            check(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_HAS_VIDEO) != null) { "“${j.getString("nome")}” não tem imagem" }
            val dur = duracaoDe(r)
            val (w, h) = num(MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH).toInt() to num(MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT).toInt()
            val deitado = num(MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION).toInt() % 180 != 0
            val quadros = num(MediaMetadataRetriever.METADATA_KEY_VIDEO_FRAME_COUNT)
            j.put("tipo", "video").put("total", dur).put("largura", if (deitado) h else w).put("altura", if (deitado) w else h)
                .put("tem_som", r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_HAS_AUDIO) != null)
                .put("quadros", if (quadros > 0 && dur > 0) quadros * SEGUNDO / dur else 30.0)
        }
    }

    /** A foto com a edição dela, num arquivo que serve para a prévia e para exportar. */
    private fun fotoPronta(c: Clipe): Uri {
        val pasta = File(app.cacheDir, "clipes").apply { mkdirs() }
        val f = File(pasta, MessageDigest.getInstance("SHA-256").digest((c.origem + c.cor).toByteArray()).take(12).joinToString("") { "%02x".format(it) } + ".jpg")
        if (!f.exists()) {
            val b = app.contentResolver.openInputStream(Uri.parse(c.origem))?.use { it.readBytes() } ?: error("Não achei “${c.nome}”")
            val foto = Motor.abrir(b, LADO_FOTO, c.cor)
            val novo = File(f.path + ".novo")
            try { novo.writeBytes(Motor.capa(foto, LADO_FOTO)) } finally { Motor.fechar(foto) }
            check(novo.renameTo(f)) { "Faltou espaço no aparelho" }
        }
        return Uri.fromFile(f)
    }

    private suspend fun composicao(f: Filme, menor: Int): Composition = withContext(Dispatchers.Default) {
        val fotos = f.clipes.filter { it.foto }.associate { it.id to fotoPronta(it) }
        montar(f, menor) { fotos.getValue(it.id) }
    }

    // ---- tocar ----

    fun mostrarEm(v: SurfaceView) {
        if (tela === v) return
        tela = v
        tocador?.setVideoSurfaceView(v)
    }

    fun largar(v: SurfaceView) {
        if (tela !== v) return
        tocador?.clearVideoSurfaceView(v)
        tela = null
    }

    private suspend fun remontar() {
        val f = filme
        if (!podeTocar || !comTocador) return
        if (f.clipes.isEmpty()) { largarTocador(); return }
        if (f.json == mostrado) return
        mostrado = f.json
        runCatching {
            val c = composicao(f, PREVIA)
            // preparar as fotos leva tempo: o app pode ter saído da frente
            if (!podeTocar) return
            val t = tocador ?: novoTocador()
            t.setComposition(c, pos.coerceAtMost((f.duracao - 1).coerceAtLeast(0)) / 1000)
            t.prepare()
        }.onFailure {
            if (it is kotlinx.coroutines.CancellationException) throw it
            mostrado = ""
            aviso((it as? IllegalStateException)?.message ?: "Não deu para mostrar o vídeo")
        }
    }

    private fun novoTocador() = CompositionPlayer.Builder(app)
        .setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MOVIE).build(), true).build().also { t ->
            tocador = t
            t.addListener(object : Player.Listener {
                override fun onIsPlayingChanged(isPlaying: Boolean) { andar(t, isPlaying) }
                // outro app pegou o som, ou o fone foi desligado
                override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) { tocando = playWhenReady }
                override fun onPlaybackStateChanged(playbackState: Int) { if (playbackState == Player.STATE_ENDED) { pausar(); pos = filme.duracao } }
                override fun onRenderedFirstFrame() { if (!mexendo) amostra = null }
                override fun onPlayerError(error: PlaybackException) { pausar(); mostrado = ""; aviso("O aparelho não conseguiu tocar esse vídeo (${error.errorCodeName})") }
            })
            tela?.let(t::setVideoSurfaceView)
        }

    private fun andar(t: Player, sim: Boolean) {
        relogio?.cancel()
        if (sim) relogio = escopo.launch { while (isActive) { pos = (t.currentPosition * 1000).coerceIn(0, filme.duracao); delay(33) } }
    }

    fun tocar() {
        val t = tocador ?: return
        if (pos >= filme.duracao - SEGUNDO / 20) ir(0)
        tocando = true
        t.play()
    }

    fun pausar() { tocando = false; tocador?.pause() }

    fun ir(t: Long) {
        pos = t.coerceIn(0, filme.duracao)
        tocador?.seekTo(pos.coerceAtMost((filme.duracao - 1).coerceAtLeast(0)) / 1000)
    }

    /** Enquanto o dedo passa pela linha do tempo: o tocador só procura quadros, sem som. */
    fun passar(sim: Boolean) {
        if (sim) pausar()
        tocador?.setScrubbingModeEnabled(sim)
    }

    /** Solta o tocador: os decodificadores são poucos e outros apps precisam deles. */
    fun parar() {
        podeTocar = false
        largarTocador()
    }

    private fun largarTocador() {
        pausar()
        relogio?.cancel()
        tocador?.release()
        tocador = null
        mostrado = ""
    }

    fun voltar() { podeTocar = true; montagens.trySend(Unit) }

    // ---- miniaturas ----

    val miniaturas = mutableStateMapOf<String, ImageBitmap>()
    private val pedidas = LruCache<String, Boolean>(600)
    private val fila = Channel<Triple<String, Clipe, Long>>(Channel.UNLIMITED)

    init {
        escopo.launch(Dispatchers.IO) {
            var aberto: Pair<String, MediaMetadataRetriever>? = null
            try {
                for ((k, c, em) in fila) {
                    val b = runCatching {
                        if (c.foto) Motor.imagens(comFoto(c) { Motor.previa(it, Motor.EDITADA, 200, 200, true) }).first()
                        else {
                            if (aberto?.first != c.origem) {
                                aberto?.second?.release()
                                aberto = c.origem to MediaMetadataRetriever().apply { setDataSource(app, Uri.parse(c.origem)) }
                            }
                            aberto!!.second.getScaledFrameAtTime(em, MediaMetadataRetriever.OPTION_CLOSEST_SYNC, 200, 200)
                        }
                    }.getOrNull() ?: continue
                    withContext(Dispatchers.Main) {
                        if (miniaturas.size > 500) { miniaturas.clear(); pedidas.evictAll() }
                        miniaturas[k] = b.asImageBitmap()
                    }
                }
            } finally { aberto?.second?.release() }
        }
    }

    private fun <T> comFoto(c: Clipe, f: (Long) -> T): T {
        val b = app.contentResolver.openInputStream(Uri.parse(c.origem))?.use { it.readBytes() } ?: error("sem foto")
        val x = Motor.abrir(b, 256, "")
        return try { f(x) } finally { Motor.fechar(x) }
    }

    fun miniatura(c: Clipe, em: Long): ImageBitmap? {
        val k = "${c.origem}|$em"
        miniaturas[k]?.let { return it }
        if (pedidas.get(k) == null) { pedidas.put(k, true); fila.trySend(Triple(k, c, em)) }
        return null
    }

    /** Capa do projeto: o começo do primeiro clipe. */
    suspend fun capa(): ByteArray = withContext(Dispatchers.IO) {
        val c = filme.clipes.firstOrNull() ?: return@withContext ByteArray(0)
        runCatching {
            if (c.foto) comFoto(c) { Motor.capa(it, 480) }
            else ler(Uri.parse(c.origem)) { r ->
                val b = r.getScaledFrameAtTime(c.entrada + minOf(SEGUNDO, (c.saida - c.entrada) / 10), MediaMetadataRetriever.OPTION_CLOSEST_SYNC, 480, 480)!!
                ByteArrayOutputStream().also { b.compress(Bitmap.CompressFormat.JPEG, 85, it) }.toByteArray()
            }
        }.getOrDefault(ByteArray(0))
    }

    // ---- cor ao vivo ----

    /** O quadro parado com a cor nova, por cima do vídeo enquanto o dedo mexe: remontar o tocador a cada passo piscaria. */
    var amostra by mutableStateOf<ImageBitmap?>(null); private set
    private val cores = Channel<Long>(Channel.CONFLATED)
    private var mexendo = false
    private var some: Job? = null

    init {
        escopo.launch(Dispatchers.Default) {
            var base: Pair<String, Bitmap>? = null
            for (id in cores) runCatching {
                val c = filme.item(id) as? Clipe ?: return@runCatching
                val em = if (c.foto) 0 else c.entrada + ((pos.coerceIn(c.inicio, c.fim) - c.inicio) * c.velocidade).toLong()
                val chave = "${c.origem}|$em|${c.giro}"
                if (base?.first != chave) base = chave to quadroDe(c, em)
                val b = base!!.second
                val t = cubo(c.cor)
                val px = IntArray(b.width * b.height).also { b.getPixels(it, 0, b.width, 0, 0, b.width, b.height) }
                val r = Bitmap.createBitmap(if (t == null) px else colorir(px, t), b.width, b.height, Bitmap.Config.ARGB_8888).asImageBitmap()
                withContext(Dispatchers.Main) { if (mexendo) amostra = r }
            }
        }
    }

    private fun quadroDe(c: Clipe, em: Long): Bitmap {
        val b = if (c.foto) comFoto(c) { Motor.imagens(Motor.previa(it, Motor.EDITADA, 640, 640, true)).first() }
        else ler(Uri.parse(c.origem)) { it.getScaledFrameAtTime(em, MediaMetadataRetriever.OPTION_CLOSEST, 640, 640) } ?: error("sem quadro")
        return if (c.giro == 0) b else Bitmap.createBitmap(b, 0, 0, b.width, b.height, android.graphics.Matrix().apply { postRotate(90f * c.giro) }, true)
    }

    fun arrastarCor(id: Long, a: String) {
        some?.cancel()
        if (!mexendo) pausar()
        mexendo = true
        arrastar(a)
        cores.trySend(id)
    }

    fun soltarCor() {
        mexendo = false
        soltar()
        // some quando o tocador mostrar o quadro novo; se ele não avisar, some sozinha
        some = escopo.launch { delay(2000); amostra = null }
    }

    // ---- exportar ----

    /** Grava em Vídeos/Estudio. Precisa do app aberto até o fim. */
    fun exportar(menor: Int, pronto: (Uri) -> Unit) {
        if (exportacao?.isActive == true) return
        // o aparelho pode não ter decodificadores para tocar e exportar ao mesmo tempo
        parar()
        progresso = 0f
        val f = filme
        exportacao = escopo.launch {
            val parcial = File(app.cacheDir, "exportando.mp4")
            try {
                parcial.delete()
                transformar(composicao(f, menor), parcial)
                val uri = withContext(Dispatchers.IO) { gravarNaGaleria(parcial) }
                aviso("Salvo em Vídeos/Estudio")
                pronto(uri)
            } catch (e: ExportException) {
                aviso("O aparelho não conseguiu exportar nesse tamanho (${e.errorCodeName})")
            } catch (e: IllegalStateException) {
                if (e !is kotlinx.coroutines.CancellationException) aviso(e.message ?: "Não deu para exportar") else throw e
            } catch (e: java.io.IOException) {
                aviso("Faltou espaço no aparelho para salvar o vídeo")
            } finally {
                parcial.delete()
                progresso = -1f
                if (!fechado) voltar()
            }
        }
    }

    fun cancelar() { exportacao?.cancel() }

    private suspend fun transformar(c: Composition, destino: File) = suspendCancellableCoroutine { fim ->
        val t = Transformer.Builder(app).setVideoMimeType(MimeTypes.VIDEO_H264).setAudioMimeType(MimeTypes.AUDIO_AAC)
            .addListener(object : Transformer.Listener {
                override fun onCompleted(composition: Composition, exportResult: ExportResult) { if (fim.isActive) fim.resume(Unit) }
                override fun onError(composition: Composition, exportResult: ExportResult, exportException: ExportException) { if (fim.isActive) fim.resumeWithException(exportException) }
            }).build()
        t.start(c, destino.path)
        val conta = escopo.launch {
            val p = ProgressHolder()
            while (isActive) { if (t.getProgress(p) == Transformer.PROGRESS_STATE_AVAILABLE) progresso = p.progress / 100f; delay(250) }
        }
        fim.invokeOnCancellation { escopo.launch(Dispatchers.Main) { t.cancel() } }
        escopo.launch { try { while (fim.isActive) delay(100) } finally { conta.cancel() } }
    }

    private fun gravarNaGaleria(de: File): Uri {
        val r = app.contentResolver
        val v = ContentValues().apply {
            put(MediaStore.Video.Media.DISPLAY_NAME, "$nome-editado.mp4")
            put(MediaStore.Video.Media.MIME_TYPE, "video/mp4")
            put(MediaStore.Video.Media.RELATIVE_PATH, "Movies/Estudio")
            put(MediaStore.Video.Media.IS_PENDING, 1)
        }
        val uri = r.insert(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, v) ?: error("Não deu para salvar o vídeo")
        try {
            (r.openOutputStream(uri) ?: error("Não deu para salvar o vídeo")).use { s -> de.inputStream().use { it.copyTo(s) } }
            r.update(uri, ContentValues().apply { put(MediaStore.Video.Media.IS_PENDING, 0) }, null, null)
        } catch (e: Exception) {
            r.delete(uri, null, null)
            throw e
        }
        return uri
    }

    private var fechado = false

    fun fechar() {
        fechado = true
        exportacao?.cancel()
        montagens.close()
        fila.close()
        cores.close()
        parar()
        Motor.filmeFechar(n)
    }

    companion object {
        /** Os testes desligam: sem os codecs de um aparelho, o tocador trava ao ser solto. */
        internal var comTocador = true

        /** Lado menor da prévia. */
        private const val PREVIA = 720
        private const val LADO_FOTO = 2560
        private val FOTOS = setOf("jpg", "jpeg", "png", "webp", "heic", "heif", "dng")
    }
}
