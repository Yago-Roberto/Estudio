// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import androidx.compose.ui.graphics.Color
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.abs
import kotlin.math.pow

/** Quadros por segundo dentro do editor de áudio. */
const val TAXA = 48_000L

/** Fundo e onda de cada faixa. */
class CorFaixa(val fundo: Color, val onda: Color)

val CORES_FAIXA = listOf(
    CorFaixa(Color(0xFF15443A), Color(0xFF7FE3BE)), CorFaixa(Color(0xFF3A2D6E), Color(0xFFBBAAFF)), CorFaixa(Color(0xFF1B3D61), Color(0xFF8CC4FF)),
    CorFaixa(Color(0xFF5E3A1C), Color(0xFFFFC48A)), CorFaixa(Color(0xFF5C2748), Color(0xFFFF9FD0)),
)

class ControleSom(val chave: String, val nome: String, val min: Float, val max: Float, val padrao: Float, val unidade: String, val passo: Float) {
    fun texto(v: Float): String {
        val n = (if (passo < 1f) "%.1f".format(v) else "%.0f".format(v)).replace('.', ',').replace('-', '−').let { if (it == "−0" || it == "−0,0") it.drop(1) else it }
        return if (unidade.isEmpty() || unidade == "%") n + unidade else "$n $unidade"
    }
}

class TipoEfeito(val chave: String, val nome: String, val controles: List<ControleSom>) {
    val icone get() = ICONES[chave] ?: "efeito"
    private companion object {
        val ICONES = mapOf("estalos" to "estalo", "zumbido" to "silencio", "compressor" to "aparar", "equalizador" to "eq", "sala" to "sala", "eco" to "eco", "tom" to "musica")
    }
}

class FormatoSom(val chave: String, val extensao: String, val qualidades: List<Int>) { val nome get() = extensao.uppercase() }

/** As listas do motor de áudio. */
object CatalogoSom {
    private val j = JSONObject(Motor.mesaCatalogo())
    val efeitos = j.getJSONArray("efeitos").lista { i ->
        getJSONObject(i).run {
            TipoEfeito(getString("chave"), getString("nome"), getJSONArray("controles").lista { k ->
                getJSONObject(k).run { ControleSom(getString("chave"), getString("nome"), getDouble("min").toFloat(), getDouble("max").toFloat(), getDouble("padrao").toFloat(), getString("unidade"), getDouble("passo").toFloat()) }
            })
        }
    }
    fun efeito(chave: String) = efeitos.first { it.chave == chave }
    /** Nome da curva pronta e os valores dela. */
    val curvas = j.getJSONArray("curvas").lista { getJSONObject(it).run { getString("nome") to getJSONObject("valores") } }
    val formatos = j.getJSONArray("formatos").lista { i -> getJSONObject(i).run { FormatoSom(getString("chave"), getString("extensao"), getJSONArray("qualidades").lista { getInt(it) }) } }
}

class EfeitoSom(j: JSONObject, val curva: Int?) {
    val id = j.getLong("id")
    val tipo = CatalogoSom.efeito(j.getString("tipo"))
    val ligado = j.getBoolean("ligado")
    val amostra = j.has("amostra")
    val valores: JSONObject = j.getJSONObject("valores")
    fun valor(chave: String) = valores.optDouble(chave, tipo.controles.first { it.chave == chave }.padrao.toDouble()).toFloat()

    /** Uma linha que diz como ele está. */
    val resumo: String get() = when {
        !ligado -> "Desligado"
        tipo.chave == "equalizador" -> curva?.let { CatalogoSom.curvas[it].first } ?: "Curva sua"
        tipo.chave == "compressor" -> tipo.controles.first { it.chave == "forca" }.run { texto(valor(chave)).replace(",0 ", " ") }
        tipo.chave == "tom" -> valor("semitons").toInt().let { (if (it > 0) "+$it" else if (it < 0) "−${-it}" else "0") + if (abs(it) == 1) " semitom" else " semitons" }
        tipo.chave == "zumbido" -> if (valor("rede") >= 0.5f) "Rede de 50 Hz" else "Rede de 60 Hz"
        else -> tipo.controles.first().run { texto(valor(chave)) }
    }
}

class Pedaco(j: JSONObject, efeito: (JSONObject) -> EfeitoSom) {
    val id = j.getLong("id")
    val nome: String = j.getString("nome")
    val velocidade = j.getDouble("velocidade")
    val invertido = j.getBoolean("invertido")
    val entrada = j.getLong("entrada")
    val duracao = j.getLong("duracao")
    val inicio = j.getLong("inicio")
    val fim = inicio + duracao
    val ganho = j.getDouble("ganho").toFloat()
    val sobe = j.getLong("sobe")
    val desce = j.getLong("desce")
    val efeitos = j.getJSONArray("efeitos").lista { efeito(getJSONObject(it)) }
    /** Muda quando a onda do arquivo muda; aparar e mover não mudam. */
    val chave = "${j.getString("fonte")}|$velocidade|$invertido"
}

class FaixaSom(j: JSONObject, val toca: Boolean, efeito: (JSONObject) -> EfeitoSom) {
    val id = j.getLong("id")
    val nome: String = j.getString("nome")
    val cor = CORES_FAIXA[j.getInt("cor") % CORES_FAIXA.size]
    val ganho = j.getDouble("ganho").toFloat()
    val mudo = j.getBoolean("mudo")
    val solo = j.getBoolean("solo")
    val efeitos = j.getJSONArray("efeitos").lista { efeito(getJSONObject(it)) }
    val pedacos = j.getJSONArray("pedacos").lista { Pedaco(getJSONObject(it), efeito) }
}

/** Retrato do projeto de áudio, lido do motor depois de cada mudança. */
class MesaSom(texto: String) {
    private val j = JSONObject(texto)
    private val curvas = j.getJSONArray("curvas").lista { i -> getJSONArray(i).let { it.getLong(0) to if (it.isNull(1)) null else it.getInt(1) } }.toMap()
    private val toca = j.getJSONArray("toca")
    val faixas = j.getJSONArray("faixas").lista { i -> FaixaSom(getJSONObject(i), toca.getBoolean(i)) { EfeitoSom(it, curvas[it.getLong("id")]) } }
    val duracao = j.getLong("duracao")
    val desfaz = j.getBoolean("desfaz")
    val refaz = j.getBoolean("refaz")
    val copiado = j.getBoolean("copiado")
    fun faixa(id: Long) = faixas.find { it.id == id }
    fun pedaco(id: Long) = faixas.firstNotNullOfOrNull { f -> f.pedacos.find { it.id == id } }
}

/** Um projeto de áudio na lista do início. */
class MesaGuardada(val id: String, val nome: String, val quando: Long, val duracao: Long, val capa: List<Pair<Int, Int>>)

/** Quem recebe um efeito: a faixa inteira ou alguns pedaços dela. */
data class Alvo(val faixa: Long, val pedacos: List<Long> = emptyList()) {
    val inteira get() = pedacos.isEmpty()
    fun json(): JSONObject = if (inteira) JSONObject().put("faixa", faixa) else JSONObject().put("pedacos", JSONArray(pedacos))
}

fun tempoSom(t: Long): String = (t.coerceAtLeast(0) * 10 / TAXA).let { d -> "%02d:%02d.%d".format(d / 600, d / 10 % 60, d % 10) }

fun decibeis(v: Float) = "%s dB".format((if (v == v.toInt().toFloat()) "%.0f" else "%.1f").format(abs(v)).replace('.', ',').let { if (v < 0) "−$it" else it })

/** Do lugar do botão no controle de volume, de 0 a 1, para decibéis. Perto de zero anda mais devagar. */
fun dbDe(p: Float) = if (p <= 0f) -60f else (12f - 72f * (1f - p).pow(1.5f))
fun lugarDe(db: Float) = 1f - ((12f - db) / 72f).coerceIn(0f, 1f).pow(1 / 1.5f)
