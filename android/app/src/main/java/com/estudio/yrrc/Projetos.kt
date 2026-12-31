// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.MessageDigest

/** Uma foto já editada: o endereço dela e os ajustes. A foto continua onde está. */
class Projeto(val origem: String, val nome: String, val ajustes: String, val quando: Long)

/** A lista de projetos recentes, num arquivo do app. */
class Projetos(ctx: Context) {
    private val pasta = File(ctx.filesDir, "projetos").apply { mkdirs() }
    private val arquivo = File(pasta, "projetos.json")

    @Synchronized
    fun lista(): List<Projeto> = runCatching {
        JSONArray(arquivo.readText()).let { a -> List(a.length()) { a.getJSONObject(it).run { Projeto(getString("origem"), getString("nome"), getString("ajustes"), getLong("quando")) } } }
    }.getOrDefault(emptyList())

    private fun chave(origem: String) = MessageDigest.getInstance("SHA-256").digest(origem.toByteArray()).take(12).joinToString("") { "%02x".format(it) }

    fun capa(origem: String) = File(pasta, chave(origem) + ".jpg")

    /** Cópia da foto que outro app mandou, quando o acesso a ela só vale por esta vez. */
    fun copia(origem: String) = File(pasta, chave(origem) + ".foto")

    @Synchronized
    fun guardar(p: Projeto, capa: ByteArray) {
        gravar(capa(p.origem), capa)
        gravarLista(listOf(p) + lista().filter { it.origem != p.origem })
    }

    @Synchronized
    fun tirar(origem: String) {
        gravarLista(lista().filter { it.origem != origem })
        capa(origem).delete()
        if (origem.startsWith("file:")) File(origem.removePrefix("file://")).takeIf { it.parentFile == pasta }?.delete()
    }

    private fun gravarLista(l: List<Projeto>) = gravar(arquivo, JSONArray(l.map { JSONObject().put("origem", it.origem).put("nome", it.nome).put("ajustes", it.ajustes).put("quando", it.quando) }).toString().toByteArray())

    // grava ao lado e troca no fim: se o celular desligar no meio, o arquivo antigo continua inteiro
    private fun gravar(f: File, b: ByteArray) {
        val novo = File(f.path + ".novo")
        novo.writeBytes(b)
        check(novo.renameTo(f)) { "Não deu para guardar o projeto" }
    }
}
