// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import androidx.activity.compose.LocalActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.window.layout.FoldingFeature
import androidx.window.layout.WindowInfoTracker
import kotlinx.coroutines.flow.map

/**
 * Dobra da tela, medida na janela. [vertical]: desce pelo meio, como a lombada de um livro.
 * [meioAberta]: o aparelho está meio aberto e a dobra separa a tela em duas partes.
 */
data class Dobra(val vertical: Boolean, val meioAberta: Boolean, val inicio: Dp, val fim: Dp)

/** Arrumação do editor. */
enum class Arranjo {
    /** Celular e tablet em pé, dobrável aberto: a foto em cima dos controles. */
    EM_PE,
    /** Celular deitado: a foto de um lado, os controles do outro. */
    DEITADO,
    /** Tablet deitado: a foto e um painel com todos os controles à vista. */
    TABLET,
    /** Dobrável meio aberto como livro: a foto numa página, os controles na outra. */
    LIVRO,
    /** Dobrável meio aberto na mesa: a foto em cima da dobra, os controles embaixo. */
    MESA,
}

fun arranjo(largura: Dp, altura: Dp, dobra: Dobra?): Arranjo {
    if (dobra != null && dobra.meioAberta) {
        if (dobra.vertical && dobra.inicio >= 280.dp && largura - dobra.fim >= 320.dp && altura >= 340.dp) return Arranjo.LIVRO
        if (!dobra.vertical && dobra.inicio >= 200.dp && altura - dobra.fim >= 310.dp) return Arranjo.MESA
    }
    return when {
        largura >= 900.dp && altura >= 560.dp && largura > altura -> Arranjo.TABLET
        largura >= 560.dp && altura < 560.dp && largura > altura -> Arranjo.DEITADO
        else -> Arranjo.EM_PE
    }
}

/** A dobra da janela, ou nulo nos aparelhos sem dobra. */
@Composable
fun dobraAtual(): Dobra? {
    val tela = LocalActivity.current ?: return null
    val achada by remember(tela) {
        WindowInfoTracker.getOrCreate(tela).windowLayoutInfo(tela)
            .map { info -> info.displayFeatures.filterIsInstance<FoldingFeature>().firstOrNull() }
    }.collectAsState(null)
    val d = achada ?: return null
    val vertical = d.orientation == FoldingFeature.Orientation.VERTICAL
    return with(LocalDensity.current) {
        if (vertical) Dobra(true, d.isSeparating, d.bounds.left.toDp(), d.bounds.right.toDp())
        else Dobra(false, d.isSeparating, d.bounds.top.toDp(), d.bounds.bottom.toDp())
    }
}
