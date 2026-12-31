// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import org.json.JSONArray
import org.json.JSONObject

const val SEGUNDO = 1_000_000L

/** Um item da linha do tempo, com o começo e o fim no tempo do filme. Tudo em microssegundos. */
sealed interface Item {
    val id: Long
    val inicio: Long
    val fim: Long
}

class Clipe(j: JSONObject, private val valores: JSONObject, override val inicio: Long, override val fim: Long) : Item {
    override val id = j.getLong("id")
    val foto = j.getString("tipo") == "foto"
    val origem: String = j.getString("origem")
    val nome: String = j.getString("nome")
    val total = j.getLong("total")
    val largura = j.getInt("largura")
    val altura = j.getInt("altura")
    val temSom = j.getBoolean("tem_som")
    val entrada = j.getLong("entrada")
    val saida = j.getLong("saida")
    val velocidade = j.getDouble("velocidade")
    val volume = j.getDouble("volume").toFloat()
    val mudo = j.getBoolean("mudo")
    val passagem = j.getLong("passagem")
    val preencher = j.getBoolean("preencher")
    val giro = j.getInt("giro")
    /** Os ajustes no formato do motor. */
    val cor: String = j.getJSONObject("cor").toString()
    val look = j.getJSONObject("cor").optInt("look")
    fun valor(chave: String) = valores.optDouble(chave, 0.0).toFloat()
}

class Som(j: JSONObject) : Item {
    override val id = j.getLong("id")
    val origem: String = j.getString("origem")
    val nome: String = j.getString("nome")
    val total = j.getLong("total")
    val entrada = j.getLong("entrada")
    val saida = j.getLong("saida")
    val velocidade = j.getDouble("velocidade")
    val volume = j.getDouble("volume").toFloat()
    val sobe = j.getLong("sobe")
    val desce = j.getLong("desce")
    override val inicio = j.getLong("inicio")
    override val fim = inicio + Math.round((saida - entrada) / velocidade)
}

class Texto(j: JSONObject) : Item {
    override val id = j.getLong("id")
    val texto: String = j.getString("texto")
    override val inicio = j.getLong("inicio")
    override val fim = inicio + j.getLong("duracao")
    /** Centro, de 0 a 1 do quadro. */
    val x = j.getDouble("x").toFloat()
    val y = j.getDouble("y").toFloat()
    /** Altura da letra em % do lado menor do quadro. */
    val tamanho = j.getDouble("tamanho").toFloat()
    val cor = j.getJSONArray("cor").let { (0xFF shl 24) or (it.getInt(0) shl 16) or (it.getInt(1) shl 8) or it.getInt(2) }
    val fundo = j.getBoolean("fundo")
}

/** Retrato do filme, lido do motor depois de cada mudança. */
class Filme(texto: String) {
    private val j = JSONObject(texto)
    private val f = j.getJSONObject("filme")
    val json: String = f.toString()
    val quadro = f.getInt("quadro")
    val clipes: List<Clipe>
    val sons = f.getJSONArray("sons").objetos().map(::Som)
    val textos = f.getJSONArray("textos").objetos().map(::Texto)
    val duracao = j.getLong("duracao")
    /** Quanto cada clipe escurece no começo e no fim. */
    val escurece = j.getJSONArray("escurece").let { a -> List(a.length()) { a.getJSONArray(it).let { e -> e.getLong(0) to e.getLong(1) } } }
    private val tamanhos = j.getJSONArray("tamanhos").let { a -> List(a.length()) { a.getJSONArray(it).let { e -> e.getInt(0) to e.getInt(1) } } }
    val aspecto = j.getDouble("aspecto").toFloat()
    val quadros = j.getInt("quadros")
    val desfaz = j.getBoolean("desfaz")
    val refaz = j.getBoolean("refaz")

    init {
        val inicios = j.getJSONArray("inicios")
        val valores = j.getJSONArray("valores")
        clipes = f.getJSONArray("clipes").objetos().mapIndexed { i, c -> Clipe(c, valores.getJSONObject(i), inicios.getLong(i), inicios.getLong(i + 1)) }
    }

    fun item(id: Long): Item? = clipes.find { it.id == id } ?: sons.find { it.id == id } ?: textos.find { it.id == id }

    /** Largura e altura do vídeo com esse lado menor: 720, 1080 ou 2160. */
    fun tamanho(menor: Int) = tamanhos[when (menor) { 720 -> 0; 2160 -> 2; else -> 1 }]
}

private fun JSONArray.objetos() = List(length()) { getJSONObject(it) }

/** Em que linha vai cada item, para nenhum cobrir o outro. */
fun linhas(itens: List<Item>): List<List<Item>> {
    val r = ArrayList<ArrayList<Item>>()
    for (i in itens) (r.find { l -> l.none { it.inicio < i.fim && i.inicio < it.fim } } ?: ArrayList<Item>().also { r += it }) += i
    return r
}

/** Uma edição, no formato que o motor entende. */
fun acao(nome: String, vararg campos: Pair<String, Any?>): String =
    JSONObject().put("acao", nome).apply { campos.forEach { (k, v) -> put(k, v ?: JSONObject.NULL) } }.toString()

fun tempo(us: Long): String = (us.coerceAtLeast(0) / (SEGUNDO / 10)).let { d -> "%d:%02d.%d".format(d / 600, d / 10 % 60, d % 10) }

/** Um projeto de vídeo na lista do início. */
class FilmeGuardado(val id: String, val nome: String, val quando: Long, val duracao: Long)
