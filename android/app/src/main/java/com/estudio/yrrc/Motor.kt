// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import android.graphics.Bitmap
import androidx.compose.ui.geometry.Offset
import org.json.JSONArray
import org.json.JSONObject
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** O motor em Rust (pasta ponte). Erros chegam como [IllegalStateException] com a frase para mostrar. */
object Motor {
    init { System.loadLibrary("ponte") }

    const val EDITADA = 0
    const val ORIGINAL = 1
    const val INTEIRA = 2
    const val SEM_MOLDURA = 3

    @JvmStatic external fun catalogo(): String
    @JvmStatic external fun abrir(dados: ByteArray, lado: Int, ajustes: String): Long
    @JvmStatic external fun fechar(n: Long)
    @JvmStatic external fun previa(n: Long, vista: Int, w: Int, h: Int, rascunho: Boolean, marca: Boolean = false, escopo: Int = 0): ByteArray
    @JvmStatic external fun looks(n: Long, lado: Int): ByteArray
    @JvmStatic external fun capa(n: Long, lado: Int): ByteArray
    @JvmStatic external fun exportar(n: Long, png: Boolean, qualidade: Int, lado: Int): ByteArray
    @JvmStatic external fun estado(n: Long): String
    @JvmStatic external fun definir(n: Long, chave: String, v: Double)
    @JvmStatic external fun acao(n: Long, nome: String, i: Int)
    @JvmStatic external fun moverCorte(n: Long, dx: Double, dy: Double, zoom: Double)
    @JvmStatic external fun puxarCorte(n: Long, x0: Double, y0: Double, x1: Double, y1: Double)
    @JvmStatic external fun apagar(n: Long, modo: Int, pontos: DoubleArray, raio: Double): Boolean
    /** Pedidos do modo Pro em JSON; a lista está em nucleo/src/pro.rs. As procuras demoram: chame fora da tela. */
    @JvmStatic external fun pro(n: Long, pedido: String)
    @JvmStatic external fun presets(pasta: String): String
    @JvmStatic external fun presetsMiniaturas(pasta: String, n: Long, lado: Int): ByteArray
    @JvmStatic external fun presetGuardar(pasta: String, n: Long, nome: String)
    @JvmStatic external fun presetAplicar(pasta: String, n: Long, nome: String)
    @JvmStatic external fun presetTirar(pasta: String, nome: String)

    // vídeo: tempos em microssegundos, edições em JSON (a lista está em nucleo/src/filme.rs)
    @JvmStatic external fun lut(ajustes: String, lado: Int): ByteArray
    @JvmStatic external fun filmeAbrir(json: String): Long
    @JvmStatic external fun filmeFechar(n: Long)
    @JvmStatic external fun filmeFazer(n: Long, acao: String): Long
    @JvmStatic external fun filmeArrastar(n: Long, acao: String)
    @JvmStatic external fun filmeHistorico(n: Long, oQue: Int)
    @JvmStatic external fun filmeEstado(n: Long): String
    @JvmStatic external fun filmeIma(n: Long, t: Long, id: Long, alcance: Long): Long
    @JvmStatic external fun filmes(pasta: String): String
    @JvmStatic external fun filmesNovo(pasta: String): String
    @JvmStatic external fun filmesLer(pasta: String, id: String): String
    @JvmStatic external fun filmesGuardar(pasta: String, id: String, nome: String, json: String, capa: ByteArray)
    @JvmStatic external fun filmesTirar(pasta: String, id: String)

    // áudio: tempos em quadros de 48 kHz, edições em JSON (a lista está em som/src/mesa.rs)
    @JvmStatic external fun mesaCatalogo(): String
    @JvmStatic external fun mesaAbrir(pasta: String, id: String): Long
    @JvmStatic external fun mesaFechar(n: Long)
    @JvmStatic external fun mesaFazer(n: Long, acao: String): String
    @JvmStatic external fun mesaArrastar(n: Long, acao: String)
    @JvmStatic external fun mesaHistorico(n: Long, oQue: Int)
    @JvmStatic external fun mesaEstado(n: Long): String
    @JvmStatic external fun mesaIma(n: Long, t: Long, sem: Long, alcance: Long): Long
    @JvmStatic external fun mesaImportar(n: Long, fd: Int, nome: String, ext: String): String
    @JvmStatic external fun mesaProgresso(n: Long): Int
    @JvmStatic external fun mesaCancelar(n: Long)
    @JvmStatic external fun mesaOnda(n: Long, pedaco: Long, de: Long, ate: Long, colunas: Int): ByteArray
    @JvmStatic external fun mesaMapa(n: Long, colunas: Int): ByteArray
    @JvmStatic external fun mesaOndaPronta(n: Long, faixa: Long, de: Long, ate: Long, colunas: Int, sem: Long): ByteArray
    @JvmStatic external fun mesaEspectro(n: Long, faixa: Long, t: Long, colunas: Int): FloatArray
    @JvmStatic external fun mesaCurva(valores: String, pontos: Int): FloatArray
    @JvmStatic external fun mesaAmostra(n: Long, alvo: String, efeito: Long, faixa: Long, de: Long, ate: Long)
    @JvmStatic external fun mesaNormalizar(n: Long, alvo: String)
    @JvmStatic external fun mesaTocar(n: Long, t: Long)
    @JvmStatic external fun mesaModo(n: Long, de: Long, ate: Long, sem: Long)
    @JvmStatic external fun mesaBloco(n: Long, saida: FloatArray): Long
    @JvmStatic external fun mesaGravar(n: Long, taxa: Int)
    @JvmStatic external fun mesaGravarBloco(n: Long, som: FloatArray, quantos: Int, canais: Int)
    @JvmStatic external fun mesaGravando(n: Long, pontos: Int): FloatArray
    @JvmStatic external fun mesaGravarFim(n: Long, guardar: Boolean): String
    @JvmStatic external fun mesaExportar(n: Long, pedido: String, para: String)
    @JvmStatic external fun mesaEntregar(n: Long, para: String): Long
    @JvmStatic external fun mesaTamanho(n: Long, pedido: String): Long
    @JvmStatic external fun mesas(pasta: String): String
    @JvmStatic external fun mesasNovo(pasta: String): String
    @JvmStatic external fun mesasNome(pasta: String, id: String): String
    @JvmStatic external fun mesaGuardar(n: Long, pasta: String, id: String, nome: String)
    @JvmStatic external fun mesasTirar(pasta: String, id: String)
    @JvmStatic external fun filmesSomNovo(pasta: String, mesa: String): String
    @JvmStatic external fun filmesMesaDoSom(origem: String): String
    @JvmStatic external fun filmesLimparSons(pasta: String)

    /** No Android os bytes são sempre RGBA; no computador, onde rodam os testes, a ordem é BGRA. */
    private val trocada by lazy {
        val f = ByteBuffer.wrap(byteArrayOf(-1, 0, 0, -1))
        Bitmap.createBitmap(1, 1, Bitmap.Config.ARGB_8888).run { copyPixelsFromBuffer(f); getPixel(0, 0) != 0xFFFF0000.toInt() }
    }

    /** Largura, altura e pixels RGBA, uma imagem atrás da outra. */
    fun imagens(b: ByteArray): List<Bitmap> = buildList {
        val f = ByteBuffer.wrap(b).order(ByteOrder.LITTLE_ENDIAN)
        while (f.remaining() >= 8) {
            val (w, h) = f.getInt() to f.getInt()
            if (trocada) for (i in f.position() until f.position() + w * h * 4 step 4) { val v = b[i]; b[i] = b[i + 2]; b[i + 2] = v }
            val parte = f.slice().apply { limit(w * h * 4) }
            add(Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888).apply { copyPixelsFromBuffer(parte) })
            f.position(f.position() + w * h * 4)
        }
    }
}

class Controle(
    val chave: String, val nome: String, val grupo: String, val min: Float,
    val max: Float = 100f, val padrao: Float = 0f, val divide: Float = 1f, val opcoes: List<String> = emptyList(),
)

class TipoMascara(val chave: String, val nome: String, val procura: Boolean, val forma: List<String>)

internal fun <T> JSONArray.lista(f: JSONArray.(Int) -> T): List<T> = List(length()) { f(it) }

/** As listas que o motor oferece: é ele quem manda, para o celular e o Windows terem o mesmo. */
object Catalogo {
    private val j = JSONObject(Motor.catalogo())
    val controles = j.getJSONArray("controles").let { a -> List(a.length()) { a.getJSONObject(it).run { Controle(getString("chave"), getString("nome"), getString("grupo"), getDouble("min").toFloat()) } } }
    val looks = j.getJSONArray("looks").let { a -> List(a.length()) { a.getString(it) } }
    val proporcoes = j.getJSONArray("proporcoes").let { a -> List(a.length()) { a.getJSONObject(it).getString("nome") } }
    val quadros = j.getJSONArray("quadros").let { a -> List(a.length()) { a.getString(it) } }

    private val pro = j.getJSONObject("pro")
    private fun fichas(nome: String) = pro.getJSONArray(nome).lista { i ->
        getJSONObject(i).run {
            Controle(getString("chave"), getString("nome"), getString("secao"), getDouble("min").toFloat(), getDouble("max").toFloat(), getDouble("padrao").toFloat(), getDouble("divide").toFloat(), getJSONArray("opcoes").lista { getString(it) })
        }
    }
    val controlesPro = fichas("controles")
    /** Cada parte do modo Pro com os controles dela: os do modo simples primeiro. */
    val secoes: List<Pair<String, List<Controle>>> = pro.getJSONArray("secoes").lista { i ->
        val s = getJSONObject(i)
        val nome = s.getString("nome")
        nome to s.getJSONArray("simples").lista { k -> controles.first { it.chave == getString(k) } } + controlesPro.filter { it.grupo == nome }
    }
    val tipos = pro.getJSONArray("tipos").lista { i -> getJSONObject(i).run { TipoMascara(getString("chave"), getString("nome"), getBoolean("procura"), getJSONArray("forma").lista { getString(it) }) } }
    val formaMascara = fichas("forma")
    val ajustesMascara = fichas("ajustes")
    val cores = pro.getJSONArray("cores").lista { getString(it) }
    val modelos = pro.getJSONArray("modelos").lista { getString(it) }
    val fontes = pro.getJSONArray("fontes").lista { getString(it) }
    private val padroes = controlesPro.associate { it.chave to it.padrao }
    fun padrao(chave: String) = padroes[chave] ?: 0f
}

class MascaraAberta(j: JSONObject) {
    val tipo = j.getString("tipo")
    val nome = j.getString("nome")
    val visivel = j.getBoolean("visivel")
    /** Já escolhe alguma coisa: o pincel sem traço ainda não. */
    val cheia = j.getBoolean("cheia")
    /** A máscara de cima que manda nos ajustes, quando esta soma, subtrai ou cruza. */
    val dona = j.getInt("dona")
    private val valores = j.getJSONObject("valores")
    fun valor(chave: String, padrao: Float) = valores.optDouble(chave, padrao.toDouble()).toFloat()
}

class TextoFoto(j: JSONObject) {
    val texto: String = j.getString("texto")
    val x = j.getDouble("x").toFloat()
    val y = j.getDouble("y").toFloat()
    val tamanho = j.getDouble("tamanho").toFloat()
    val cor = j.getInt("cor")
    val fonte = j.getInt("fonte")
    /** Meia largura e meia altura na imagem pronta. */
    val caixa = j.getJSONArray("caixa").let { Offset(it.getDouble(0).toFloat(), it.getDouble(1).toFloat()) }
    fun json(texto: String = this.texto, x: Float = this.x, y: Float = this.y, tamanho: Float = this.tamanho, cor: Int = this.cor, fonte: Int = this.fonte): JSONObject =
        JSONObject().put("texto", texto).put("x", x.toDouble()).put("y", y.toDouble()).put("tamanho", tamanho.toDouble()).put("cor", cor).put("fonte", fonte)
}

/** Retrato da edição, lido do motor depois de cada mudança. */
class Estado(texto: String) {
    private val j = JSONObject(texto)
    private val valores = j.getJSONObject("valores")
    val look = j.getInt("look")
    val proporcao = j.getInt("proporcao")
    val apagados = j.getInt("apagados")
    val desfaz = j.getBoolean("desfaz")
    val refaz = j.getBoolean("refaz")
    val mudou = j.getBoolean("mudou")
    val largura = j.getInt("largura")
    val altura = j.getInt("altura")
    val original = j.getJSONArray("original").let { maxOf(it.getInt(0), it.getInt(1)) to it.getInt(0).toLong() * it.getInt(1) }
    val ajustes: String = j.getString("ajustes")
    fun valor(chave: String) = valores.optDouble(chave, Catalogo.padrao(chave).toDouble()).toFloat()

    private val pro = j.getJSONObject("pro")
    val mascaras = pro.getJSONArray("mascaras").lista { MascaraAberta(getJSONObject(it)) }
    val mascara = pro.optInt("mascara", -1)
    val aberta get() = mascaras.getOrNull(mascara)
    val mostrar = pro.getInt("mostrar")
    private fun JSONArray.pontos() = lista { i -> getJSONArray(i).let { Offset(it.getDouble(0).toFloat(), it.getDouble(1).toFloat()) } }
    val pegas = pro.getJSONArray("pegas").pontos()
    val curvas = pro.getJSONArray("curvas").lista { getJSONArray(it).pontos() }
    val textos = pro.getJSONArray("textos").lista { TextoFoto(getJSONObject(it)) }
    val data = if (pro.isNull("data")) null else pro.getString("data")
}
