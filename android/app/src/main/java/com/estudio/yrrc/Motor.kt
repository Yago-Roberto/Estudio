// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import android.graphics.Bitmap
import org.json.JSONObject
import java.nio.ByteBuffer
import java.nio.ByteOrder

/** O motor em Rust (pasta ponte). Erros chegam como [IllegalStateException] com a frase para mostrar. */
object Motor {
    init { System.loadLibrary("ponte") }

    const val EDITADA = 0
    const val ORIGINAL = 1
    const val INTEIRA = 2

    @JvmStatic external fun catalogo(): String
    @JvmStatic external fun abrir(dados: ByteArray, lado: Int, ajustes: String): Long
    @JvmStatic external fun fechar(n: Long)
    @JvmStatic external fun previa(n: Long, vista: Int, w: Int, h: Int, rascunho: Boolean): ByteArray
    @JvmStatic external fun looks(n: Long, lado: Int): ByteArray
    @JvmStatic external fun capa(n: Long, lado: Int): ByteArray
    @JvmStatic external fun exportar(n: Long, png: Boolean, qualidade: Int, lado: Int): ByteArray
    @JvmStatic external fun estado(n: Long): String
    @JvmStatic external fun definir(n: Long, chave: String, v: Double)
    @JvmStatic external fun acao(n: Long, nome: String, i: Int)
    @JvmStatic external fun moverCorte(n: Long, dx: Double, dy: Double, zoom: Double)
    @JvmStatic external fun puxarCorte(n: Long, x0: Double, y0: Double, x1: Double, y1: Double)
    @JvmStatic external fun apagar(n: Long, modo: Int, pontos: DoubleArray, raio: Double): Boolean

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

class Controle(val chave: String, val nome: String, val grupo: String, val min: Float)

/** As listas que o motor oferece: é ele quem manda, para o celular e o Windows terem o mesmo. */
object Catalogo {
    private val j = JSONObject(Motor.catalogo())
    val controles = j.getJSONArray("controles").let { a -> List(a.length()) { a.getJSONObject(it).run { Controle(getString("chave"), getString("nome"), getString("grupo"), getDouble("min").toFloat()) } } }
    val looks = j.getJSONArray("looks").let { a -> List(a.length()) { a.getString(it) } }
    val proporcoes = j.getJSONArray("proporcoes").let { a -> List(a.length()) { a.getJSONObject(it).getString("nome") } }
    val quadros = j.getJSONArray("quadros").let { a -> List(a.length()) { a.getString(it) } }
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
    fun valor(chave: String) = valores.optDouble(chave, 0.0).toFloat()
}
