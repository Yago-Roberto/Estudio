// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Test

class ArranjoTest {
    private fun dobra(vertical: Boolean, meio: Boolean, em: Int) = Dobra(vertical, meio, em.dp, em.dp)

    private fun confere(esperado: Arranjo, dobra: Dobra?, vararg janelas: Pair<Int, Int>) =
        janelas.forEach { (l, a) -> assertEquals("$l x $a", esperado, arranjo(l.dp, a.dp, dobra)) }

    @Test fun celular() {
        confere(Arranjo.EM_PE, null, 360 to 780, 411 to 891, 445 to 411)
        confere(Arranjo.DEITADO, null, 640 to 360, 891 to 411, 1040 to 480)
    }

    @Test fun tablet() {
        confere(Arranjo.TABLET, null, 1280 to 800, 960 to 600)
        // em pé, meia tela e um terço da tela
        confere(Arranjo.EM_PE, null, 800 to 1280, 640 to 800, 420 to 800)
        // dividido em cima e embaixo
        confere(Arranjo.DEITADO, null, 1280 to 400)
    }

    @Test fun dobravel() {
        // aberto e esticado, a dobra não separa nada
        confere(Arranjo.EM_PE, dobra(true, false, 336), 673 to 841)
        confere(Arranjo.EM_PE, dobra(false, false, 336), 841 to 673)
        confere(Arranjo.LIVRO, dobra(true, true, 336), 673 to 841)
        confere(Arranjo.MESA, dobra(false, true, 336), 841 to 673)
        // tipo flip
        confere(Arranjo.MESA, dobra(false, true, 480), 412 to 960)
        // sem altura para os controles embaixo da dobra
        confere(Arranjo.EM_PE, dobra(false, true, 400), 412 to 700)
    }
}
