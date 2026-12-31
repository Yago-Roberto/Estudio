// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.LaunchedEffect
import android.graphics.Color
import androidx.core.content.IntentCompat

class MainActivity : ComponentActivity() {
    private val modelo: Modelo by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            // o editor é sempre escuro, para a cor da foto não enganar
            val escuro = modelo.edicao != null || isSystemInDarkTheme()
            LaunchedEffect(escuro) {
                val barra = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT) { escuro }
                enableEdgeToEdge(barra, barra)
            }
            EstudioTheme(escuro) { App(modelo) }
        }
        if (savedInstanceState == null) receber(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        receber(intent)
    }

    private fun receber(i: Intent) {
        val uri = when (i.action) {
            Intent.ACTION_EDIT -> i.data
            Intent.ACTION_SEND -> IntentCompat.getParcelableExtra(i, Intent.EXTRA_STREAM, Uri::class.java)
            else -> null
        }
        // só fotos de outros apps: um endereço file: poderia apontar para dentro deste
        if (uri?.scheme == "content") modelo.abrir(uri, Ferramenta.Ajustar)
    }

    override fun onStop() {
        super.onStop()
        modelo.guardarAgora()
    }
}
