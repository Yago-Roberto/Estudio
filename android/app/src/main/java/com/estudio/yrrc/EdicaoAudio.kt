// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import android.annotation.SuppressLint
import android.app.Application
import android.content.BroadcastReceiver
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes
import android.media.AudioDeviceInfo
import android.media.AudioFocusRequest
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import android.net.Uri
import android.os.ParcelFileDescriptor
import android.provider.MediaStore
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import kotlin.concurrent.thread

/** A onda de uma parte de um arquivo: máximo e médio de cada coluna, um byte para cada. */
class OndaSom(val chave: String, val de: Long, val ate: Long, val dados: ByteArray) {
    val colunas get() = dados.size / 2
    fun maior(i: Int) = (dados[i * 2].toInt() and 255) / 255f
    fun media(i: Int) = (dados[i * 2 + 1].toInt() and 255) / 255f
}

/** O efeito aberto na tela. [direto]: vale na hora, sem Cancelar e Aplicar. */
class EfeitoAberto(val alvo: Alvo, val id: Long, val direto: Boolean)

/** O que a tela de gravação mostra. A onda é máximo e médio, um par por 20 ms. */
class Gravando(val duracao: Long, val nivel: Float, val onda: FloatArray, val pausada: Boolean)

/** Um projeto de áudio aberto: as faixas no motor, o tocador, o gravador e o que a tela mostra. */
class EdicaoAudio(
    private val app: Application, private val n: Long, private val pasta: String, val id: String, val nome: String,
    /** O som do vídeo que está sendo editado aqui, ou nulo. */
    val doVideo: Long?,
    private val escopo: CoroutineScope, private val aviso: (String) -> Unit, private val mudou: () -> Unit,
) {
    var mesa by mutableStateOf(MesaSom(Motor.mesaEstado(n))); private set
    /** Onde a agulha está, em quadros. */
    var pos by mutableLongStateOf(0L); private set
    var faixa by mutableLongStateOf(mesa.faixas.firstOrNull()?.id ?: 0L); private set
    var pedaco by mutableLongStateOf(0L); private set
    /** O trecho marcado na [faixa]. */
    var trecho by mutableStateOf<Pair<Long, Long>?>(null); private set
    var tocando by mutableStateOf(false); private set
    var repetir by mutableStateOf(false); private set
    /** Volume de cada lado agora, de 0 a 1. */
    var niveis by mutableStateOf(0f to 0f); private set
    var aberto by mutableStateOf<EfeitoAberto?>(null); private set
    /** Tocando sem o efeito aberto, para comparar. */
    var semEfeito by mutableStateOf(false); private set
    /** O trabalho demorado em curso e quanto dele já foi. */
    var trabalho by mutableStateOf<String?>(null); private set
    var progresso by mutableFloatStateOf(0f); private set
    /** Conta as mudanças, para as ondas prontas se refazerem. */
    var versao by mutableLongStateOf(0L); private set
    private var fechada = false

    val faixaEscolhida get() = mesa.faixa(faixa)
    val pedacoEscolhido get() = mesa.pedaco(pedaco)
    val efeito: EfeitoSom? get() = aberto?.let { a -> efeitosDe(a.alvo).find { it.id == a.id } }
    fun efeitosDe(a: Alvo) = if (a.inteira) mesa.faixa(a.faixa)?.efeitos.orEmpty() else a.pedacos.firstNotNullOfOrNull { mesa.pedaco(it) }?.efeitos.orEmpty()

    // ---- edição ----

    private fun <T> tentar(f: () -> T): T? = runCatching(f).onFailure { aviso(it.message ?: "Não deu para fazer isso") }.getOrNull()

    fun fazer(a: String): List<Long>? {
        val r = tentar { JSONArray(Motor.mesaFazer(n, a)).lista { getLong(it) } }
        ler()
        r?.firstOrNull()?.let { escolherPedaco(it) }
        return r
    }

    /** Enquanto o dedo arrasta: cada passo parte de como estava. Ao soltar, [soltar]. */
    fun arrastar(a: String) { tentar { Motor.mesaArrastar(n, a) }; ler(false) }
    fun soltar() { Motor.mesaHistorico(n, 0); ler() }
    fun desfazer() { Motor.mesaHistorico(n, 1); ler() }
    fun refazer() { Motor.mesaHistorico(n, 2); ler() }

    /** Encaixa nas pontas dos outros pedaços e na agulha. */
    fun ima(t: Long, sem: Long, alcance: Long): Long? =
        listOfNotNull(Motor.mesaIma(n, t, sem, alcance).takeIf { it >= 0 }, pos.takeIf { kotlin.math.abs(it - t) <= alcance }).minByOrNull { kotlin.math.abs(it - t) }

    private fun ler(guardar: Boolean = true) {
        mesa = MesaSom(Motor.mesaEstado(n))
        versao++
        if (mesa.faixa(faixa) == null) { faixa = mesa.faixas.firstOrNull()?.id ?: 0L; trecho = null }
        if (mesa.pedaco(pedaco) == null) pedaco = 0L
        if (aberto != null && efeito == null) { aberto = null; semEfeito = false; modo() }
        if (!tocando && pos > mesa.duracao) pos = mesa.duracao
        mapas.trySend(Unit)
        if (guardar) mudou()
    }

    fun escolherFaixa(id: Long) { if (faixa != id) { faixa = id; pedaco = 0; trecho = null; modo() } }
    fun escolherPedaco(id: Long) {
        pedaco = id
        mesa.faixas.find { f -> f.pedacos.any { it.id == id } }?.let { faixa = it.id }
        trecho = null
        modo()
    }
    fun marcar(id: Long, a: Long, b: Long) {
        faixa = id
        pedaco = 0
        val (de, ate) = minOf(a, b).coerceAtLeast(0) to maxOf(a, b)
        trecho = if (ate - de < TAXA / 200) null else de to ate
        modo()
    }
    fun largar() { pedaco = 0; trecho = null; modo() }

    /** Uma edição que vale no trecho marcado. [some]: o trecho deixa de existir. */
    fun noTrecho(nome: String, some: Boolean = true) {
        val (de, ate) = trecho ?: return
        val f = faixa
        if (fazer(acao(nome, "faixa" to f, "de" to de, "ate" to ate)) != null && some) { trecho = null; modo(); if (nome != "silenciar") ir(de) }
    }

    fun dividir() {
        val f = mesa.faixas.find { x -> x.id == faixa && x.pedacos.any { it.inicio < pos && pos < it.fim } } ?: mesa.faixas.find { x -> x.pedacos.any { it.inicio < pos && pos < it.fim } }
        fazer(acao("dividir", "faixa" to (f?.id ?: faixa), "em" to pos))
    }

    fun colar() { val em = trecho?.first ?: pos; trecho = null; fazer(acao("colar", "faixa" to faixa, "em" to em)) }

    /** Os pedaços em que uma edição de pedaço vale: o trecho (cortado agora), o escolhido ou a faixa toda. */
    fun alcance(soTrecho: Boolean = true): List<Long> {
        val t = trecho
        if (soTrecho && t != null) return fazer(acao("separar", "faixa" to faixa, "de" to t.first, "ate" to t.second)).orEmpty()
        if (pedaco != 0L) return listOf(pedaco)
        return faixaEscolhida?.pedacos?.map { it.id }.orEmpty()
    }

    /** Muda a velocidade fora da tela: a primeira vez de cada velocidade refaz o som. */
    fun velocidade(ids: List<Long>, v: Double) = demorado("Mudando a velocidade…") {
        Motor.mesaFazer(n, acao("velocidade", "ids" to JSONArray(ids), "valor" to v))
    }

    fun normalizar(a: Alvo) { tentar { Motor.mesaNormalizar(n, a.json().toString()) }; ler() }

    private fun demorado(oQue: String, f: () -> Unit) {
        if (trabalho != null) return
        trabalho = oQue
        progresso = 0f
        val conta = escopo.launch { while (isActive) { delay(100); progresso = Motor.mesaProgresso(n) / 1000f } }
        escopo.launch {
            val r = withContext(Dispatchers.Default) { runCatching(f) }
            conta.cancel()
            trabalho = null
            if (fechada) return@launch
            r.onFailure { if (it.message != "Cancelado") aviso(it.message ?: "Não deu certo") }
            ler()
        }
    }

    fun cancelar() = Motor.mesaCancelar(n)

    // ---- efeitos ----

    /** O alvo que a pessoa vê marcado agora. */
    fun alvo(inteira: Boolean): Alvo? = if (inteira) faixaEscolhida?.let { Alvo(it.id) } else {
        val f = faixa
        alcance().takeIf { it.isNotEmpty() }?.let { Alvo(f, it) }
    }

    /** Põe um efeito e abre os controles dele. */
    fun porEfeito(tipo: TipoEfeito, inteira: Boolean, direto: Boolean) {
        if (aberto != null) fecharEfeito(true)
        val marcado = trecho
        if (!direto) Motor.mesaHistorico(n, 3)
        val a = alvo(inteira)
        if (a == null || tentar { Motor.mesaFazer(n, acao("por_efeito", "alvo" to a.json(), "tipo" to tipo.chave)) } == null) { if (!direto) Motor.mesaHistorico(n, 5); ler(); return }
        ler()
        trecho = marcado
        efeitosDe(a).lastOrNull()?.let { aberto = EfeitoAberto(a, it.id, direto) }
    }

    fun abrirEfeito(a: Alvo, id: Long, direto: Boolean) {
        if (aberto != null) fecharEfeito(true)
        if (!direto) Motor.mesaHistorico(n, 3)
        aberto = EfeitoAberto(a, id, direto)
    }

    fun fecharEfeito(aplicar: Boolean) {
        val a = aberto ?: return
        aberto = null
        semEfeito = false
        modo()
        if (!a.direto) Motor.mesaHistorico(n, if (aplicar) 4 else 5)
        ler()
    }

    fun valores(vararg v: Pair<String, Float>) = aberto?.let { a -> arrastar(acao("valor_efeito", "alvo" to a.alvo.json(), "efeito" to a.id, "valores" to JSONObject().apply { v.forEach { put(it.first, it.second.toDouble()) } })) }
    fun curvaPronta(i: Int) = aberto?.let { a -> fazer(acao("valor_efeito", "alvo" to a.alvo.json(), "efeito" to a.id, "valores" to CatalogoSom.curvas[i].second)) }
    fun ligarEfeito(a: Alvo, id: Long, sim: Boolean) { fazer(acao("ligar_efeito", "alvo" to a.json(), "efeito" to id, "valor" to sim)) }
    fun tirarEfeito(a: Alvo, id: Long) { fazer(acao("tirar_efeito", "alvo" to a.json(), "efeito" to id)) }

    /** Mede o ruído no trecho marcado; sem trecho, o efeito volta a procurar sozinho. */
    fun amostra(usar: Boolean) {
        val a = aberto ?: return
        val t = trecho
        if (!usar) { fazer(acao("amostra_ruido", "alvo" to a.alvo.json(), "efeito" to a.id, "amostra" to JSONArray())); return }
        if (t == null) return
        tentar { Motor.mesaAmostra(n, a.alvo.json().toString(), a.id, faixa, t.first, t.second) }?.let { aviso("Amostra do ruído guardada") }
        ler()
    }

    /** A parte do som que a tela do efeito mostra e toca: até 10 segundos em volta da agulha. */
    val janela: Pair<Long, Long> get() {
        val a = aberto?.alvo
        val p = if (a == null) emptyList() else if (a.inteira) mesa.faixa(a.faixa)?.pedacos.orEmpty() else a.pedacos.mapNotNull { mesa.pedaco(it) }
        val (de, ate) = (p.minOfOrNull { it.inicio } ?: 0L) to (p.maxOfOrNull { it.fim } ?: TAXA)
        val c = (pos - 5 * TAXA).coerceIn(de, maxOf(de, ate - 10 * TAXA))
        return c to minOf(ate, c + 10 * TAXA)
    }

    suspend fun ondaPronta(de: Long, ate: Long, sem: Long): OndaSom? = withContext(Dispatchers.Default) {
        runCatching { OndaSom("", de, ate, Motor.mesaOndaPronta(n, aberto?.alvo?.faixa ?: faixa, de, ate, 240, sem)) }.getOrNull()
    }

    suspend fun espectro(colunas: Int): FloatArray = withContext(Dispatchers.Default) { runCatching { Motor.mesaEspectro(n, aberto?.alvo?.faixa ?: faixa, pos, colunas) }.getOrDefault(FloatArray(0)) }

    fun ouvir(sem: Boolean) {
        val (de, ate) = janela
        semEfeito = sem
        modo()
        if (!tocando) { if (pos !in de until ate) ir(de); tocar() }
    }

    // ---- ondas ----

    val ondas = mutableStateMapOf<Long, OndaSom>()
    var mapa by mutableStateOf<OndaSom?>(null); private set
    private val pedidas = HashMap<Long, String>()
    private val fila = Channel<Triple<Pedaco, LongRange, Int>>(Channel.UNLIMITED)
    private val mapas = Channel<Unit>(Channel.CONFLATED)

    init {
        escopo.launch {
            for ((p, r, c) in fila) {
                val d = withContext(Dispatchers.Default) { runCatching { Motor.mesaOnda(n, p.id, r.first, r.last, c) }.getOrNull() }
                if (d != null) ondas[p.id] = OndaSom(p.chave, r.first, r.last, d)
            }
        }
        escopo.launch {
            for (x in mapas) {
                withContext(Dispatchers.Default) { runCatching { OndaSom("", 0, mesa.duracao, Motor.mesaMapa(n, 300)) }.getOrNull() }?.let { mapa = it }
                delay(200)
            }
        }
        mapas.trySend(Unit)
    }

    /** A onda do pedaço entre dois pontos do arquivo. Devolve a que há, e pede outra se ela não serve mais. */
    fun onda(p: Pedaco, de: Long, ate: Long, colunas: Int): OndaSom? {
        val o = ondas[p.id]?.takeIf { it.chave == p.chave }
        val passo = (ate - de).toFloat() / colunas
        val serve = o != null && o.de <= de && o.ate >= ate && (o.ate - o.de).toFloat() / o.colunas in passo * 0.6f..passo * 1.6f
        if (!serve) {
            // uma tela a mais de cada lado, para rolar sem esperar
            val sobra = ate - de
            val r = maxOf(0, de - sobra)..ate + sobra
            val pedido = "${p.chave}|$r|$colunas"
            if (pedidas[p.id] != pedido) { pedidas[p.id] = pedido; fila.trySend(Triple(p, r, (colunas * (r.last - r.first) / sobra.coerceAtLeast(1)).toInt().coerceIn(1, 6000))) }
        }
        return o
    }

    // ---- a parte à vista ----

    /** Quadros em um dp, e o primeiro quadro à vista. */
    var escala by mutableFloatStateOf(0f); private set
    var desde by mutableLongStateOf(0L); private set
    var largura by mutableFloatStateOf(0f); private set
    val vista get() = (largura * escala).toLong()

    fun medir(dp: Float) {
        if (dp <= 0f || dp == largura) return
        val antes = vista
        largura = dp
        if (antes == 0L) caber() else escala = (antes / dp).coerceAtLeast(MENOR)
    }

    fun caber() { desde = 0; escala = (maxOf(mesa.duracao * 1.04f, TAXA * 10f) / largura.coerceAtLeast(1f)) }

    fun rolar(quadros: Long): Boolean {
        val antes = desde
        desde = (desde + quadros).coerceIn(0, maxOf(0L, mesa.duracao - vista / 2))
        return desde != antes
    }

    /** [foco]: o ponto que fica parado, de 0 a 1 na largura. */
    fun ampliar(vezes: Float, foco: Float) {
        val fixo = desde + (vista * foco).toLong()
        escala = (escala / vezes).coerceIn(MENOR, maxOf(mesa.duracao * 1.5f, TAXA * 30f) / largura.coerceAtLeast(1f))
        desde = fixo - (vista * foco).toLong()
        rolar(0)
    }

    private fun acompanhar() { if (vista > 0 && (pos > desde + vista * 0.92f || pos < desde)) { desde = pos - vista / 12; rolar(0) } }

    // ---- tocar ----

    private var tocador: Tocador? = null
    private var relogio: Job? = null
    private val som = app.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    private val foco = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
        .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
        .setOnAudioFocusChangeListener { if (it < 0) escopo.launch { pausar() } }.build()
    /** O fone foi desligado: não é para sair tocando no alto-falante. */
    private val fone = object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { pausar() } }

    init { ContextCompat.registerReceiver(app, fone, IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY), ContextCompat.RECEIVER_NOT_EXPORTED) }

    /** Diz ao motor o que repetir e que efeito deixar de fora. */
    private fun modo() {
        val (de, ate) = when {
            aberto?.direto == false -> janela
            repetir -> trecho ?: (0L to mesa.duracao)
            else -> 0L to 0L
        }
        runCatching { Motor.mesaModo(n, de, ate, if (semEfeito) aberto?.id ?: 0 else 0) }
    }

    fun trocarRepetir() { repetir = !repetir; modo() }

    fun tocar() {
        if (tocando || mesa.duracao == 0L || gravando != null) return
        if (som.requestAudioFocus(foco) == AudioManager.AUDIOFOCUS_REQUEST_FAILED) { aviso("Outro app está usando o som"); return }
        val t = trecho
        if (pos >= mesa.duracao - TAXA / 20) pos = 0
        if (repetir && t != null && pos !in t.first until t.second) pos = t.first
        tocando = true
        comecar()
    }

    private fun comecar() {
        tocador?.parar()
        Motor.mesaTocar(n, pos)
        modo()
        val t = Tocador(n).also { tocador = it }
        relogio?.cancel()
        relogio = escopo.launch {
            while (isActive) {
                delay(33)
                t.onde()?.let { pos = it; niveis = t.picos; acompanhar() }
                if (t.acabou) { t.erro?.let(aviso); pausar(); if (t.erro == null) pos = mesa.duracao; break }
            }
        }
    }

    fun pausar() {
        if (!tocando) return
        tocando = false
        niveis = 0f to 0f
        relogio?.cancel()
        tocador?.parar()
        tocador = null
        som.abandonAudioFocusRequest(foco)
    }

    fun ir(t: Long) {
        pos = t.coerceIn(0, mesa.duracao)
        if (tocando) comecar() else acompanhar()
    }

    /** Enquanto o dedo passa pela régua. */
    fun passar(t: Long) { pausar(); pos = t.coerceIn(0, mesa.duracao) }

    // ---- gravar ----

    var gravando by mutableStateOf<Gravando?>(null); private set
    var microfones by mutableStateOf<List<AudioDeviceInfo>>(emptyList()); private set
    var microfone by mutableStateOf<AudioDeviceInfo?>(null); private set
    private var gravador: Gravador? = null
    private var olheiro: Job? = null

    fun usarMicrofone(m: AudioDeviceInfo) { microfone = m; gravador?.usar(m) }

    /** Precisa da permissão do microfone, que a tela pede antes. */
    fun gravar() {
        if (gravador != null) return
        pausar()
        fecharEfeito(true)
        microfones = som.getDevices(AudioManager.GET_DEVICES_INPUTS).filter { it.type in MICROFONES }.distinctBy { it.type }
        if (microfone == null || microfones.none { it.id == microfone?.id }) microfone = microfones.firstOrNull { it.type != AudioDeviceInfo.TYPE_BUILTIN_MIC } ?: microfones.firstOrNull()
        val g = tentar { Motor.mesaGravar(n, TAXA.toInt()); Gravador(n, microfone) } ?: run { runCatching { Motor.mesaGravarFim(n, false) }; return }
        gravador = g
        gravando = Gravando(0, 0f, FloatArray(0), false)
        // se o app cair, o projeto já existe e a gravação é recuperada ao abrir
        mudou()
        olheiro = escopo.launch {
            while (isActive) {
                delay(50)
                // o nível cai aos poucos: o microfone pode entregar o som em blocos maiores que este passo
                val v = runCatching { Motor.mesaGravando(n, 1000) }.getOrNull() ?: continue
                gravando = Gravando(v[0].toLong(), if (g.pausado) 0f else maxOf(v[1], (gravando?.nivel ?: 0f) * 0.75f), v.copyOfRange(2, v.size), g.pausado)
                g.erro?.let { aviso(it); terminarGravacao(true); return@launch }
            }
        }
    }

    fun pausarGravacao() {
        val g = gravador ?: return
        g.pausado = !g.pausado
        gravando = gravando?.run { Gravando(duracao, 0f, onda, g.pausado) }
    }

    /** O que foi gravado entra numa faixa nova, a partir da agulha. */
    fun terminarGravacao(guardar: Boolean) {
        val g = gravador ?: return
        gravador = null
        olheiro?.cancel()
        g.parar()
        val em = pos
        val vazia = mesa.faixas.isEmpty()
        trabalho = if (guardar) "Guardando a gravação…" else null
        escopo.launch {
            val r = withContext(Dispatchers.Default) { runCatching { Motor.mesaGravarFim(n, guardar) } }
            trabalho = null
            gravando = null
            if (fechada) return@launch
            r.onFailure { aviso(it.message ?: "Não deu para guardar a gravação") }.onSuccess { if (it.isNotEmpty()) por(JSONArray().put(JSONObject(it)), em) }
            if (vazia) caber()
        }
    }

    private fun por(novos: JSONArray, em: Long) { fazer(acao("por", "novos" to novos, "inicio" to em)) }

    // ---- arquivos ----

    /** Copia os arquivos para o projeto, cada um numa faixa. Devolve quantos entraram. */
    suspend fun importar(uris: List<Uri>): Int {
        val novos = JSONArray()
        trabalho = "Abrindo o som…"
        val conta = escopo.launch { while (isActive) { delay(100); progresso = Motor.mesaProgresso(n) / 1000f } }
        for (u in uris) {
            progresso = 0f
            withContext(Dispatchers.IO) { runCatching { JSONObject(Motor.mesaImportar(n, abrirArquivo?.invoke(u) ?: descritor(u), nomeDe(app, u, "Som"), extensao(u))) } }
                .onSuccess { novos.put(it) }.onFailure { if (it.message != "Cancelado") aviso((it as? IllegalStateException)?.message ?: "Não deu para abrir esse som") }
        }
        conta.cancel()
        trabalho = null
        if (fechada || novos.length() == 0) return 0
        val vazia = mesa.faixas.isEmpty()
        por(novos, 0)
        if (vazia) caber()
        return novos.length()
    }

    private fun extensao(u: Uri): String {
        val t = app.contentResolver.getType(u)?.let { android.webkit.MimeTypeMap.getSingleton().getExtensionFromMimeType(it) }
        return t ?: u.lastPathSegment.orEmpty().substringAfterLast('.', "")
    }

    private fun descritor(u: Uri): Int {
        val d = app.contentResolver.openFileDescriptor(u, "r") ?: error("Não achei esse arquivo")
        if (d.statSize >= 0) return d.detachFd()
        // arquivos da nuvem chegam sem dar para voltar atrás: passa antes por uma cópia
        val c = File.createTempFile("som", null, app.cacheDir)
        try {
            ParcelFileDescriptor.AutoCloseInputStream(d).use { e -> c.outputStream().use { e.copyTo(it) } }
            return ParcelFileDescriptor.open(c, ParcelFileDescriptor.MODE_READ_ONLY).detachFd()
        } finally { c.delete() }
    }

    fun tamanho(pedido: String) = runCatching { Motor.mesaTamanho(n, pedido) }.getOrDefault(0)

    /** Grava em Música/Estudio. */
    fun exportar(f: FormatoSom, pedido: String, pronto: (Uri) -> Unit) {
        pausar()
        var uri: Uri? = null
        val parcial = File(app.cacheDir, "exportando.${f.extensao}")
        demorado("Exportando…") {
            try {
                Motor.mesaExportar(n, pedido, parcial.path)
                uri = gravarNaBiblioteca(parcial, f)
            } catch (_: java.io.IOException) { error("Faltou espaço no aparelho para salvar o som") } finally { parcial.delete() }
            escopo.launch(Dispatchers.Main) { uri?.let { aviso("Salvo em Música/Estudio"); pronto(it) } }
        }
    }

    /** O som pronto num arquivo, para voltar ao vídeo. */
    fun entregar(destino: () -> String, pronto: (String, Long) -> Unit) {
        pausar()
        fecharEfeito(true)
        demorado("Preparando o som…") {
            val c = destino()
            val total = Motor.mesaEntregar(n, c)
            escopo.launch(Dispatchers.Main) { pronto(c, total * 1_000_000 / TAXA) }
        }
    }

    private fun gravarNaBiblioteca(de: File, f: FormatoSom): Uri {
        val r = app.contentResolver
        val v = ContentValues().apply {
            put(MediaStore.Audio.Media.DISPLAY_NAME, "$nome.${f.extensao}")
            put(MediaStore.Audio.Media.MIME_TYPE, f.mime)
            put(MediaStore.Audio.Media.RELATIVE_PATH, "Music/Estudio")
            put(MediaStore.Audio.Media.IS_PENDING, 1)
        }
        val uri = r.insert(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, v) ?: error("Não deu para salvar o som")
        try {
            (r.openOutputStream(uri) ?: error("Não deu para salvar o som")).use { s -> de.inputStream().use { it.copyTo(s) } }
            r.update(uri, ContentValues().apply { put(MediaStore.Audio.Media.IS_PENDING, 0) }, null, null)
        } catch (e: Exception) {
            r.delete(uri, null, null)
            throw e
        }
        return uri
    }

    fun guardar() = Motor.mesaGuardar(n, pasta, id, nome)

    /** O app saiu da frente: o Android corta o microfone, então a gravação termina e fica guardada. */
    fun parar() { pausar(); terminarGravacao(true) }

    fun fechar() {
        fechada = true
        pausar()
        gravador?.parar()
        olheiro?.cancel()
        if (gravador != null) runCatching { Motor.mesaGravarFim(n, false) }
        app.unregisterReceiver(fone)
        fila.close()
        mapas.close()
        Motor.mesaFechar(n)
    }

    companion object {
        /** Os testes trocam: no computador o Android de mentira não dá um arquivo de verdade ao motor. */
        internal var abrirArquivo: ((Uri) -> Int)? = null

        /** De perto, quatro quadros por dp. */
        private const val MENOR = 4f
        private val MICROFONES = setOf(AudioDeviceInfo.TYPE_BUILTIN_MIC, AudioDeviceInfo.TYPE_WIRED_HEADSET, AudioDeviceInfo.TYPE_USB_DEVICE, AudioDeviceInfo.TYPE_USB_HEADSET)
    }
}

val FormatoSom.mime get() = when (extensao) { "mp3" -> "audio/mpeg"; "m4a" -> "audio/mp4"; "flac" -> "audio/flac"; else -> "audio/x-wav" }

/** Puxa o som do motor e entrega ao aparelho, numa linha só dele. */
private class Tocador(private val n: Long) {
    @Volatile private var vivo = true
    @Volatile var acabou = false; private set
    @Volatile var erro: String? = null; private set
    @Volatile var picos = 0f to 0f; private set
    /** Que parte do projeto está em cada quadro já entregue. */
    private val blocos = ArrayDeque<Pair<Long, Long>>()
    private val saida: AudioTrack = AudioFormat.Builder().setSampleRate(TAXA.toInt()).setChannelMask(AudioFormat.CHANNEL_OUT_STEREO).setEncoding(AudioFormat.ENCODING_PCM_FLOAT).build().let { f ->
        val menor = AudioTrack.getMinBufferSize(f.sampleRate, f.channelMask, f.encoding).coerceAtLeast(4096)
        AudioTrack.Builder().setAudioFormat(f).setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_MUSIC).build())
            .setBufferSizeInBytes(maxOf(menor, BLOCO * 8 * 4)).setTransferMode(AudioTrack.MODE_STREAM).build()
    }
    private val linha = thread(name = "tocador", priority = Thread.MAX_PRIORITY) {
        try {
            saida.play()
            val b = FloatArray(BLOCO * 2 + 2)
            var foram = 0L
            while (vivo) {
                val t = Motor.mesaBloco(n, b)
                if (t < 0) break
                synchronized(blocos) { blocos.addLast(foram to t); while (blocos.size > 64) blocos.removeFirst() }
                picos = b[BLOCO * 2] to b[BLOCO * 2 + 1]
                var i = 0
                while (vivo && i < BLOCO * 2) {
                    val k = saida.write(b, i, BLOCO * 2 - i, AudioTrack.WRITE_BLOCKING)
                    if (k < 0) error("O aparelho não conseguiu tocar o som")
                    i += k
                }
                foram += BLOCO
            }
            // o resto que ainda está na fila do aparelho
            if (vivo) saida.stop()
            while (vivo && (saida.playbackHeadPosition.toLong() and 0xFFFFFFFFL) < foram) Thread.sleep(10)
        } catch (e: Exception) { erro = e.message ?: "O aparelho não conseguiu tocar o som" }
        acabou = true
    }

    /** O quadro do projeto que está saindo agora. */
    fun onde(): Long? {
        if (!vivo || acabou) return null
        val ja = saida.playbackHeadPosition.toLong() and 0xFFFFFFFFL
        return synchronized(blocos) { blocos.lastOrNull { it.first <= ja }?.let { it.second + ja - it.first } }
    }

    fun parar() {
        vivo = false
        runCatching { saida.pause(); saida.flush() }
        linha.join(500)
        saida.release()
    }

    private companion object { const val BLOCO = 1024 }
}

/** Lê o microfone e passa ao motor, que grava direto no disco. */
@SuppressLint("MissingPermission")
private class Gravador(n: Long, microfone: AudioDeviceInfo?) {
    @Volatile private var vivo = true
    @Volatile var pausado = false
    @Volatile var erro: String? = null; private set
    private val entrada = AudioRecord.Builder().setAudioSource(MediaRecorder.AudioSource.MIC)
        .setAudioFormat(AudioFormat.Builder().setSampleRate(TAXA.toInt()).setChannelMask(AudioFormat.CHANNEL_IN_MONO).setEncoding(AudioFormat.ENCODING_PCM_FLOAT).build())
        .setBufferSizeInBytes(maxOf(AudioRecord.getMinBufferSize(TAXA.toInt(), AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_FLOAT) * 4, 65_536)).build()

    init {
        check(entrada.state == AudioRecord.STATE_INITIALIZED) { "O microfone não respondeu" }
        microfone?.let { entrada.preferredDevice = it }
        entrada.startRecording()
    }

    private val linha = thread(name = "gravador", priority = Thread.MAX_PRIORITY) {
        val b = FloatArray(1024)
        try {
            while (vivo) {
                val k = entrada.read(b, 0, b.size, AudioRecord.READ_BLOCKING)
                if (k < 0) error("O microfone parou de responder")
                // em pausa o microfone continua lendo, e o som é jogado fora
                if (!pausado && k > 0) Motor.mesaGravarBloco(n, b, k, 1)
            }
        } catch (e: Exception) { if (vivo) erro = e.message ?: "O microfone parou de responder" }
    }

    fun usar(m: AudioDeviceInfo) { entrada.preferredDevice = m }

    fun parar() {
        vivo = false
        linha.join(1000)
        runCatching { entrada.stop() }
        entrada.release()
    }
}
