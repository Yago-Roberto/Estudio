// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import android.app.ActivityManager
import android.app.Application
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.MediaStore
import android.provider.OpenableColumns
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import kotlin.math.sqrt

/** Lado maior da cópia usada na tela. */
private const val LADO = 2048

enum class Ferramenta { Cortar, Looks, Ajustar, Apagar, Mascaras, Moldura }

private data class Pedido(val vista: Int, val w: Int, val h: Int, val rascunho: Boolean, val versao: Int, val marca: Boolean, val escopo: Int)

/** Uma foto aberta no motor e o que a tela mostra dela. */
class Edicao(val n: Long, val origem: String, val nome: String, ferramenta: Ferramenta, private val escopo: CoroutineScope, private val pasta: String, private val avisar: (String) -> Unit, private val mudou: () -> Unit) {
    var estado by mutableStateOf(Estado(Motor.estado(n))); private set
    var imagem by mutableStateOf<ImageBitmap?>(null); private set
    /** De que vista é a [imagem]: o traço do apagador só vale sobre a foto inteira. */
    var vista by mutableStateOf(Motor.EDITADA); private set
    var looks by mutableStateOf<List<ImageBitmap>>(emptyList()); private set
    var ferramenta by mutableStateOf(ferramenta); private set
    var apagando by mutableStateOf(false); private set
    /** O que está sendo procurado na foto, ou nulo. */
    var procurando by mutableStateOf<String?>(null); private set
    /** O próximo toque na foto escolhe o cinza de referência. */
    var contaGotas by mutableStateOf(false); private set
    /** 0 nada, 1 histograma, 2 forma de onda. */
    var qualEscopo by mutableStateOf(0); private set
    var grafico by mutableStateOf<ImageBitmap?>(null); private set
    var texto by mutableStateOf(-1)
    /** O que está aberto no painel Pro. Fica aqui, e não na tela, para dobrar o aparelho não fechar nada. */
    var secao by mutableStateOf(0)
    var canal by mutableStateOf(0)
    var parte by mutableStateOf(0)
    var tom by mutableStateOf(0)
    var presets by mutableStateOf<List<String>>(emptyList()); private set
    var capasPresets by mutableStateOf<List<ImageBitmap>>(emptyList()); private set
    private var fechada = false

    private val pedidos = Channel<Pedido>(Channel.CONFLATED)
    private var ultimo: Pedido? = null
    private var versao = 0
    private var original = false
    private var mexendo = false
    private var tam = 0 to 0
    private var versaoApagar = Int.MAX_VALUE
    private var miniaturas: Job? = null

    init {
        escopo.launch {
            for (p in pedidos) {
                // a foto pode ter sido fechada enquanto o pedido esperava
                val b = withContext(Dispatchers.Default) { runCatching { Motor.imagens(Motor.previa(n, p.vista, p.w, p.h, p.rascunho, p.marca, p.escopo)).map { it.asImageBitmap() } } }
                b.getOrNull()?.let { imagem = it.first(); vista = p.vista; grafico = it.getOrNull(1) }
                if (p.versao >= versaoApagar) { apagando = false; versaoApagar = Int.MAX_VALUE }
            }
        }
        refazerLooks()
        lerPresets()
    }

    fun tamanho(w: Int, h: Int) { tam = w.coerceIn(16, LADO) to h.coerceIn(16, LADO); pedir() }

    private fun pedir() {
        if (tam.first == 0) return
        val v = if (original) Motor.ORIGINAL else when (ferramenta) {
            Ferramenta.Apagar -> Motor.INTEIRA
            Ferramenta.Cortar, Ferramenta.Mascaras -> Motor.SEM_MOLDURA
            else -> if (contaGotas) Motor.SEM_MOLDURA else Motor.EDITADA
        }
        val p = Pedido(v, tam.first, tam.second, mexendo, versao, ferramenta == Ferramenta.Mascaras && !original, qualEscopo)
        if (p != ultimo) { ultimo = p; pedidos.trySend(p) }
    }

    private fun refazerLooks() {
        miniaturas?.cancel()
        miniaturas = escopo.launch {
            delay(150)
            looks = withContext(Dispatchers.Default) { runCatching { Motor.imagens(Motor.looks(n, 200)).map { it.asImageBitmap() } }.getOrDefault(looks) }
        }
    }

    private fun lerPresets() {
        escopo.launch {
            withContext(Dispatchers.IO) {
                runCatching { JSONArray(Motor.presets(pasta)).let { a -> List(a.length()) { a.getString(it) } } to Motor.imagens(Motor.presetsMiniaturas(pasta, n, 200)).map { it.asImageBitmap() } }
            }.getOrNull()?.let { (nomes, capas) -> presets = nomes; capasPresets = capas }
        }
    }

    /** Roda fora da tela o que demora; o erro vira aviso. */
    private fun demorado(oQue: String, f: () -> Unit) {
        if (procurando != null) return
        procurando = oQue
        escopo.launch {
            val r = withContext(Dispatchers.Default) { runCatching(f) }
            procurando = null
            if (fechada) return@launch
            r.onFailure { avisar(it.message ?: "Não deu certo") }
            mexer { }
        }
    }

    fun guardarPreset(nome: String) {
        runCatching { Motor.presetGuardar(pasta, n, nome) }.onSuccess { avisar("Preset guardado"); lerPresets() }.onFailure { avisar(it.message ?: "Não deu para guardar o preset") }
    }
    fun aplicarPreset(nome: String) = demorado("Aplicando…") { Motor.presetAplicar(pasta, n, nome) }
    fun tirarPreset(nome: String) { runCatching { Motor.presetTirar(pasta, nome) }; lerPresets() }

    private fun pedido(faz: String, campos: Array<out Pair<String, Any?>>) =
        JSONObject().put("faz", faz).apply { campos.forEach { (k, v) -> put(k, if (v is Float) v.toDouble() else v ?: JSONObject.NULL) } }.toString()

    /** Um pedido do modo Pro. [vivo]: o dedo ainda está arrastando. */
    fun pro(faz: String, vararg campos: Pair<String, Any?>, vivo: Boolean = false) =
        mexer(vivo) { runCatching { Motor.pro(n, pedido(faz, campos)) }.onFailure { avisar(it.message ?: "Não deu certo") } }

    fun novaMascara(t: TipoMascara) {
        val p = pedido("mascara_nova", arrayOf("tipo" to t.chave))
        if (t.procura) demorado("Procurando…") { Motor.pro(n, p) } else pro("mascara_nova", "tipo" to t.chave)
    }

    fun volta(pontos: List<Offset>) {
        val p = pedido("mascara_volta", arrayOf("pontos" to emJson(pontos)))
        demorado("Procurando…") { Motor.pro(n, p) }
    }

    fun nivelar() = demorado("Procurando…") { Motor.pro(n, pedido("nivelar", emptyArray())) }

    fun emJson(pontos: List<Offset>) = JSONArray().apply { pontos.forEach { put(JSONArray().put(it.x.toDouble()).put(it.y.toDouble())) } }

    /** Mexe em vários controles num passo só. Os de máscara levam "m:" na frente. */
    fun definir(vararg v: Pair<String, Float>) = mexer(true) { v.forEach { (k, x) -> Motor.definir(n, k, x.toDouble()) } }

    fun pedirCinza(sim: Boolean) { contaGotas = sim; pedir() }
    fun trocarEscopo(q: Int) { qualEscopo = q; if (q == 0) grafico = null; pedir() }

    private fun mexer(vivo: Boolean = false, f: () -> Unit) {
        f()
        versao++
        mexendo = vivo
        estado = Estado(Motor.estado(n))
        pedir()
        if (!vivo) { refazerLooks(); mudou() }
    }

    /** Enquanto o dedo arrasta. Ao soltar, [soltar]. */
    fun definir(chave: String, v: Float) = mexer(true) { Motor.definir(n, chave, v.toDouble()) }
    fun moverCorte(dx: Float, dy: Float, zoom: Float) = mexer(true) { Motor.moverCorte(n, dx.toDouble(), dy.toDouble(), zoom.toDouble()) }
    fun soltar() = acao("confirmar")
    fun acao(nome: String, i: Int = 0) = mexer { Motor.acao(n, nome, i) }
    fun puxarCorte(x0: Float, y0: Float, x1: Float, y1: Float) = mexer { Motor.puxarCorte(n, x0.toDouble(), y0.toDouble(), x1.toDouble(), y1.toDouble()) }

    fun apagar(modo: Int, pontos: List<Offset>, raio: Float) {
        val p = DoubleArray(pontos.size * 2) { (if (it % 2 == 0) pontos[it / 2].x else pontos[it / 2].y).toDouble() }
        apagando = true
        mexer { if (!Motor.apagar(n, modo, p, raio.toDouble())) apagando = false }
        versaoApagar = versao
    }

    fun mostrarOriginal(sim: Boolean) { original = sim; pedir() }
    fun trocar(f: Ferramenta) { ferramenta = f; original = false; contaGotas = false; pedir() }
    fun fechar() { fechada = true; pedidos.close(); miniaturas?.cancel(); Motor.fechar(n) }
}

/** O nome do arquivo, sem a extensão. */
fun nomeDe(app: Context, uri: Uri, padrao: String): String = runCatching {
    app.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { if (it.moveToFirst()) it.getString(0) else null }
}.getOrNull().let { it ?: uri.lastPathSegment?.substringAfterLast('/') }?.substringBeforeLast('.') ?: padrao

class Modelo(private val app: Application) : AndroidViewModel(app) {
    private val projetos = Projetos(app)
    private val gravacao = Mutex()
    var lista by mutableStateOf<List<Projeto>>(emptyList()); private set
    var edicao by mutableStateOf<Edicao?>(null); private set
    var ocupado by mutableStateOf<String?>(null); private set
    var recado by mutableStateOf<String?>(null)
    private var espera: Job? = null
    private var guardado = ""
    private val gosto = app.getSharedPreferences("gosto", Context.MODE_PRIVATE)
    /** As ferramentas avançadas estão à vista. */
    var pro by mutableStateOf(gosto.getBoolean("pro", false)); private set

    fun trocarPro() {
        pro = !pro
        gosto.edit().putBoolean("pro", pro).apply()
        edicao?.run {
            trocarEscopo(if (pro) 1 else 0)
            if (!pro && (ferramenta == Ferramenta.Mascaras || ferramenta == Ferramenta.Moldura)) trocar(Ferramenta.Ajustar)
        }
    }

    private val pastaFilmes = File(app.filesDir, "filmes").path
    var filmes by mutableStateOf<List<FilmeGuardado>>(emptyList()); private set
    var video by mutableStateOf<EdicaoVideo?>(null); private set
    private var filmeGuardado = ""

    private val pastaMesas = File(app.filesDir, "mesas").path
    var mesas by mutableStateOf<List<MesaGuardada>>(emptyList()); private set
    /** Pode estar por cima de um vídeo aberto, editando um som dele. */
    var audio by mutableStateOf<EdicaoAudio?>(null); private set
    private var versaoGuardada = 0L

    init {
        viewModelScope.launch {
            lista = withContext(Dispatchers.IO) { projetos.lista() }
            // nada está aberto ainda: é a hora de apagar sons que nenhum vídeo usa
            filmes = withContext(Dispatchers.IO) { runCatching { Motor.filmesLimparSons(pastaFilmes) }; lerFilmes() }
            mesas = withContext(Dispatchers.IO) { lerMesas() }
        }
    }

    private fun lerMesas(): List<MesaGuardada> = JSONArray(Motor.mesas(pastaMesas)).lista { i ->
        getJSONObject(i).run { MesaGuardada(getString("id"), getString("nome"), getLong("quando") * 1000, getLong("duracao"), getJSONArray("capa").lista { k -> getJSONArray(k).let { it.getInt(0) to it.getInt(1) } }) }
    }

    private suspend fun mostrarAudio(id: String, nome: String, doVideo: Long? = null): EdicaoAudio {
        val n = withContext(Dispatchers.IO) { Motor.mesaAbrir(pastaMesas, id) }
        return EdicaoAudio(app, n, pastaMesas, id, nome, doVideo, viewModelScope, { recado = it }) { depois() }.also {
            // já nasce com algo a desfazer: uma gravação que o app não chegou a fechar foi recuperada
            versaoGuardada = if (it.mesa.desfaz) -1 else it.versao
            if (it.mesa.desfaz) { recado = "Recuperei uma gravação interrompida"; depois() }
            audio = it
        }
    }

    /** Começa um projeto de áudio com esses arquivos, ou vazio, para gravar. */
    fun novoAudio(uris: List<Uri>, pronto: () -> Unit = {}) {
        if (ocupado != null) return
        ocupado = "Abrindo…"
        viewModelScope.launch {
            fechar()
            runCatching {
                val id = withContext(Dispatchers.IO) { Motor.mesasNovo(pastaMesas) }
                val nome = uris.firstOrNull()?.let { nomeDe(app, it, "Som") } ?: ("Gravação " + java.text.SimpleDateFormat("dd-MM HH'h'mm", java.util.Locale.ROOT).format(java.util.Date()))
                mostrarAudio(id, nome)
            }.onSuccess { a ->
                ocupado = null
                pronto()
                if (uris.isNotEmpty() && a.importar(uris) == 0 && audio === a) fechar()
            }.onFailure { recado = it.message ?: "Não deu para abrir esse som" }
            ocupado = null
        }
    }

    fun abrirAudio(id: String) {
        if (ocupado != null) return
        ocupado = "Abrindo…"
        viewModelScope.launch {
            fechar()
            runCatching { mostrarAudio(id, withContext(Dispatchers.IO) { Motor.mesasNome(pastaMesas, id) }) }.onFailure { recado = it.message ?: "Não deu para abrir o projeto" }
            ocupado = null
        }
    }

    /** Abre um som do vídeo no editor de áudio. Se ele já veio de lá, volta ao mesmo projeto. */
    fun levarAoAudio(s: Som) {
        val v = video ?: return
        if (ocupado != null) return
        ocupado = "Abrindo…"
        v.parar()
        viewModelScope.launch {
            runCatching {
                val antes = Motor.filmesMesaDoSom(s.origem).takeIf { x -> x.isNotEmpty() && mesas.any { it.id == x } }
                if (antes != null) mostrarAudio(antes, withContext(Dispatchers.IO) { Motor.mesasNome(pastaMesas, antes) }, s.id)
                else mostrarAudio(withContext(Dispatchers.IO) { Motor.mesasNovo(pastaMesas) }, s.nome, s.id).also { a ->
                    ocupado = null
                    if (a.importar(listOf(Uri.parse(s.origem))) == 0) voltar()
                    else a.mesa.faixas.firstOrNull()?.let { f ->
                        // no vídeo toca só uma parte do arquivo; o resto continua ali para puxar
                        val p = f.pedacos.first().id
                        a.fazer(acao("aparar", "id" to p, "ponta" to "fim", "em" to s.saida * TAXA / SEGUNDO))
                        a.fazer(acao("aparar", "id" to p, "ponta" to "inicio", "em" to s.entrada * TAXA / SEGUNDO))
                        a.fazer(acao("mover", "id" to p, "faixa" to f.id, "inicio" to 0))
                        a.largar()
                        a.caber()
                    }
                }
            }.onFailure { recado = it.message ?: "Não deu para abrir esse som"; if (audio == null) v.voltar() }
            ocupado = null
        }
    }

    /** O som editado volta ao vídeo no lugar do que estava. */
    fun devolverAoVideo() {
        val a = audio ?: return
        val v = video ?: return
        a.entregar({ Motor.filmesSomNovo(pastaFilmes, a.id) }) { caminho, total ->
            v.fazer(acao("trocar_som", "id" to a.doVideo, "origem" to Uri.fromFile(File(caminho)).toString(), "total" to total))
            voltar()
        }
    }

    private suspend fun guardarAudio() {
        val a = audio ?: return
        withContext(NonCancellable) {
            gravacao.withLock {
                if (a.versao == versaoGuardada && a.gravando == null) return@withLock
                // um projeto que nunca teve som não entra na lista
                if (a.mesa.faixas.isEmpty() && a.gravando == null && mesas.none { it.id == a.id }) return@withLock
                val v = a.versao
                runCatching {
                    mesas = withContext(Dispatchers.IO) { a.guardar(); lerMesas() }
                    versaoGuardada = v
                }.onFailure { recado = "Não deu para guardar o projeto" }
            }
        }
    }

    private suspend fun fecharAudio() {
        val a = audio ?: return
        a.fecharEfeito(false)
        guardarAudio()
        audio = null
        a.fechar()
        // nada foi aberto nem gravado: a pasta vazia não fica
        if (mesas.none { it.id == a.id }) withContext(Dispatchers.IO) { runCatching { Motor.mesasTirar(pastaMesas, a.id) } }
    }

    /** Mais arquivos no projeto de áudio aberto. */
    fun maisSons(uris: List<Uri>) { val a = audio ?: return; viewModelScope.launch { a.importar(uris) } }

    fun tirarMesa(id: String) {
        viewModelScope.launch { mesas = withContext(Dispatchers.IO) { runCatching { Motor.mesasTirar(pastaMesas, id) }; lerMesas() } }
    }

    private fun lerFilmes(): List<FilmeGuardado> = JSONArray(Motor.filmes(pastaFilmes)).let { a ->
        List(a.length()) { a.getJSONObject(it).run { FilmeGuardado(getString("id"), getString("nome"), getLong("quando") * 1000, getLong("duracao")) } }
    }

    /** Começa um vídeo com esses arquivos. */
    fun novoVideo(uris: List<Uri>) {
        if (ocupado != null || uris.isEmpty()) return
        ocupado = "Abrindo…"
        viewModelScope.launch {
            fechar()
            runCatching {
                val meus = withContext(Dispatchers.IO) { uris.map { Uri.parse(guardarAcesso(it)) } }
                val id = withContext(Dispatchers.IO) { Motor.filmesNovo(pastaFilmes) }
                mostrarVideo(id, nomeDe(app, uris.first(), "Vídeo"), "").acrescentar(meus)
            }.onFailure { recado = "Não deu para abrir esses arquivos" }
            ocupado = null
        }
    }

    fun abrirVideo(id: String) {
        if (ocupado != null) return
        ocupado = "Abrindo…"
        viewModelScope.launch {
            fechar()
            runCatching {
                val j = JSONObject(withContext(Dispatchers.IO) { Motor.filmesLer(pastaFilmes, id) })
                mostrarVideo(id, j.getString("nome"), j.getJSONObject("filme").toString())
            }.onSuccess { filmeGuardado = it.filme.json }.onFailure { recado = it.message ?: "Não deu para abrir o projeto" }
            ocupado = null
        }
    }

    private fun mostrarVideo(id: String, nome: String, json: String) =
        EdicaoVideo(app, id, nome, json, viewModelScope, { recado = it }) { depois() }.also { filmeGuardado = it.filme.json; video = it }

    /** Põe mais arquivos no vídeo aberto. */
    fun acrescentar(uris: List<Uri>, som: Boolean = false) {
        val v = video ?: return
        viewModelScope.launch {
            val meus = runCatching { withContext(Dispatchers.IO) { uris.map { Uri.parse(guardarAcesso(it)) } } }.getOrElse { recado = "Não deu para abrir esse arquivo"; return@launch }
            if (som) meus.forEach(v::acrescentarSom) else v.acrescentar(meus)
        }
    }

    private suspend fun guardarVideo() {
        val v = video ?: return
        withContext(NonCancellable) {
            gravacao.withLock {
                val j = v.filme.json
                if (j == filmeGuardado) return@withLock
                runCatching {
                    val capa = v.capa()
                    filmes = withContext(Dispatchers.IO) { Motor.filmesGuardar(pastaFilmes, v.id, v.nome, j, capa); lerFilmes() }
                    filmeGuardado = j
                }.onFailure { recado = "Não deu para guardar o projeto" }
            }
        }
    }

    fun tirarFilme(id: String) {
        viewModelScope.launch { filmes = withContext(Dispatchers.IO) { runCatching { Motor.filmesTirar(pastaFilmes, id) }; lerFilmes() } }
    }

    fun capaFilme(id: String) = File(pastaFilmes, "$id.jpg")

    /** O app saiu da frente ou voltou: o tocador só existe com a tela à vista. */
    fun aVista(sim: Boolean) {
        audio?.let { if (!sim) it.parar(); return }
        video?.let { if (it.progresso < 0) { if (sim) it.voltar() else it.parar() } }
    }

    fun abrir(uri: Uri, ferramenta: Ferramenta) {
        if (ocupado != null) return
        ocupado = "Abrindo a foto…"
        viewModelScope.launch {
            fechar()
            runCatching {
                withContext(Dispatchers.IO) {
                    val origem = guardarAcesso(uri)
                    val bytes = app.contentResolver.openInputStream(Uri.parse(origem))?.use { it.readBytes() } ?: error("Não achei essa foto")
                    val antes = projetos.lista().find { it.origem == origem }
                    Triple(Motor.abrir(bytes, LADO, antes?.ajustes ?: ""), origem, antes?.nome ?: nomeDe(app, uri, "Foto"))
                }
            }.onSuccess { (n, origem, nome) ->
                guardado = ""
                edicao = Edicao(n, origem, nome, ferramenta, viewModelScope, File(app.filesDir, "presets").path, { recado = it }) { depois() }.also { it.trocarEscopo(if (pro) 1 else 0) }
                depois()
            }.onFailure {
                recado = if (it is IllegalStateException) it.message else "Não achei essa foto. Ela foi movida ou apagada?"
            }
            ocupado = null
        }
    }

    /** Pede para poder reabrir a foto depois. Se quem mandou não deixa, fica uma cópia no app. */
    private fun guardarAcesso(uri: Uri): String {
        if (uri.scheme == "file") return uri.toString()
        val r = app.contentResolver
        if (r.persistedUriPermissions.any { it.uri == uri }) return uri.toString()
        return try {
            r.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
            uri.toString()
        } catch (_: SecurityException) {
            val f = projetos.copia(uri.toString())
            if (!f.exists()) r.openInputStream(uri)?.use { e -> f.outputStream().use { e.copyTo(it) } }
            Uri.fromFile(f).toString()
        }
    }

    private fun depois() {
        espera?.cancel()
        espera = viewModelScope.launch { delay(1500); guardar() }
    }

    suspend fun guardar() {
        guardarVideo()
        guardarAudio()
        val e = edicao ?: return
        // sair da tela não pode cancelar a gravação no meio
        withContext(NonCancellable) {
            gravacao.withLock {
                val a = e.estado.ajustes
                if (guardado == e.origem + a) return@withLock
                runCatching {
                    lista = withContext(Dispatchers.IO) {
                        projetos.guardar(Projeto(e.origem, e.nome, a, System.currentTimeMillis()), Motor.capa(e.n, 480))
                        projetos.lista()
                    }
                    guardado = e.origem + a
                }.onFailure { recado = "Não deu para guardar o projeto" }
            }
        }
    }

    fun guardarAgora() { viewModelScope.launch { guardar() } }

    private suspend fun fechar() {
        espera?.cancel()
        fecharAudio()
        guardar()
        val e = edicao
        edicao = null
        e?.fechar()
        val v = video
        video = null
        v?.fechar()
    }

    fun voltar() {
        if (ocupado != null) return
        val v = video
        // do áudio aberto por cima de um vídeo, volta ao vídeo
        viewModelScope.launch { if (audio != null && v != null) { fecharAudio(); v.voltar() } else fechar() }
    }

    fun tirar(p: Projeto) {
        viewModelScope.launch {
            lista = withContext(Dispatchers.IO) { projetos.tirar(p.origem); projetos.lista() }
            try { app.contentResolver.releasePersistableUriPermission(Uri.parse(p.origem), Intent.FLAG_GRANT_READ_URI_PERMISSION) } catch (_: SecurityException) { }
        }
    }

    fun capa(p: Projeto) = projetos.capa(p.origem)

    /** Salva uma cópia em Imagens/Estudio. A original não muda. */
    fun salvar(png: Boolean = false, qualidade: Int = 95, lado: Int = 0, pronta: (Uri) -> Unit = {}) {
        val e = edicao ?: return
        if (ocupado != null) return
        ocupado = "Salvando…"
        viewModelScope.launch {
            runCatching {
                withContext(Dispatchers.Default) {
                    val teto = ladoQueCabe(e.estado)
                    val l = if (teto == 0) lado else if (lado == 0) teto else minOf(lado, teto)
                    gravarNaGaleria(Motor.exportar(e.n, png, qualidade, l), e.nome, png) to (l != lado)
                }
            }.onSuccess { (uri, menor) ->
                recado = if (menor) "Salva em Imagens/Estudio, menor que a original: faltou memória para o tamanho cheio" else "Salva em Imagens/Estudio"
                pronta(uri)
            }.onFailure { recado = (it as? IllegalStateException)?.message ?: "Não deu para salvar a foto" }
            ocupado = null
        }
    }

    /** Fotos enormes não cabem na memória do celular: devolve o lado maior que cabe, ou 0 se cabe inteira. */
    private fun ladoQueCabe(e: Estado): Int {
        val m = ActivityManager.MemoryInfo()
        (app.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).getMemoryInfo(m)
        val (maior, pixels) = e.original
        val cabem = m.availMem * 0.75 / BYTES_POR_PIXEL
        return if (pixels <= cabem) 0 else (maxOf(e.largura, e.altura) * sqrt(cabem / pixels)).toInt().coerceIn(1024, maior)
    }

    private fun gravarNaGaleria(b: ByteArray, nome: String, png: Boolean): Uri {
        val r = app.contentResolver
        val v = ContentValues().apply {
            put(MediaStore.Images.Media.DISPLAY_NAME, "$nome-editada" + if (png) ".png" else ".jpg")
            put(MediaStore.Images.Media.MIME_TYPE, if (png) "image/png" else "image/jpeg")
            put(MediaStore.Images.Media.RELATIVE_PATH, "Pictures/Estudio")
            put(MediaStore.Images.Media.IS_PENDING, 1)
        }
        val uri = r.insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, v) ?: error("Não deu para salvar a foto")
        try {
            (r.openOutputStream(uri) ?: error("Não deu para salvar a foto")).use { it.write(b) }
            r.update(uri, ContentValues().apply { put(MediaStore.Images.Media.IS_PENDING, 0) }, null, null)
        } catch (e: Exception) {
            r.delete(uri, null, null)
            throw e
        }
        return uri
    }

    override fun onCleared() { edicao?.fechar(); audio?.fechar(); video?.fechar() }

    private companion object {
        /** O pico medido ao exportar fotos de 24 a 48 megapixels. */
        const val BYTES_POR_PIXEL = 48.0
    }
}
