// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import androidx.compose.runtime.snapshots.Snapshot

/**
 * O Compose avisa a tela das mudanças por uma fila que vale para o processo todo. Se um teste acaba com um aviso
 * na fila, o simulador joga a fila fora e o Compose do teste seguinte fica esperando por ele, com a tela parada.
 * No aparelho a fila nunca é jogada fora.
 */
fun acordar() = Snapshot.sendApplyNotifications()
