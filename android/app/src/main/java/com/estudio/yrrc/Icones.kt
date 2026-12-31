// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
package com.estudio.yrrc

import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

private val prontos = HashMap<String, ImageVector>()

private fun desenho(nome: String): ImageVector = prontos.getOrPut(nome) {
    ImageVector.Builder(nome, 24.dp, 24.dp, 24f, 24f).apply {
        tracos(nome).forEach {
            addPath(addPathNodes(it), stroke = SolidColor(Color.Black), strokeLineWidth = if (nome == "pontos") 2.6f else 1.6f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round)
        }
    }.build()
}

/** Ícone em traço do app. [descricao] nula quando o texto ao lado já diz o que é. */
@Composable
fun Icone(nome: String, descricao: String?, lado: Dp = 24.dp, cor: Color = LocalContentColor.current) =
    Icon(desenho(nome), descricao, Modifier.size(lado), cor)

private fun tracos(nome: String): List<String> = when (nome) {
    "inicio" -> listOf("M4.5,11 L12,4.75 L19.5,11 V18 A1.5,1.5 0 0 1 18,19.5 H6 A1.5,1.5 0 0 1 4.5,18 Z", "M9.75,19.5 V14.5 H14.25 V19.5")
    "foto" -> listOf("M6,4.75 H18 A1.75,1.75 0 0 1 19.75,6.5 V17.5 A1.75,1.75 0 0 1 18,19.25 H6 A1.75,1.75 0 0 1 4.25,17.5 V6.5 A1.75,1.75 0 0 1 6,4.75 Z", "M4.5,16.5 L9,12 L13,16 L15.5,13.5 L19.5,17.5", "M14.25,9 A1.25,1.25 0 1 0 16.75,9 A1.25,1.25 0 1 0 14.25,9 Z")
    "exportar" -> listOf("M12,14.5 V4.5", "M8.25,8 L12,4.25 L15.75,8", "M5,14.5 V17.5 A2,2 0 0 0 7,19.5 H17 A2,2 0 0 0 19,17.5 V14.5")
    "busca" -> listOf("M4.75,10.75 A6,6 0 1 0 16.75,10.75 A6,6 0 1 0 4.75,10.75 Z", "M15.25,15.25 L19.5,19.5")
    "voltar" -> listOf("M14.5,5 L7.5,12 L14.5,19")
    "desfazer" -> listOf("M5.25,9.5 H14.5 A4.75,4.75 0 0 1 14.5,19 H9.5", "M8,6.75 L5.25,9.5 L8,12.25")
    "refazer" -> listOf("M18.75,9.5 H9.5 A4.75,4.75 0 0 0 9.5,19 H14.5", "M16,6.75 L18.75,9.5 L16,12.25")
    "comparar" -> listOf("M6,5 H18 A1.75,1.75 0 0 1 19.75,6.75 V17.25 A1.75,1.75 0 0 1 18,19 H6 A1.75,1.75 0 0 1 4.25,17.25 V6.75 A1.75,1.75 0 0 1 6,5 Z", "M12,3.25 V20.75")
    "cortar" -> listOf("M7,3.5 V15.25 A1.75,1.75 0 0 0 8.75,17 H20.5", "M3.5,7 H15.25 A1.75,1.75 0 0 1 17,8.75 V20.5")
    "luz" -> listOf("M8.5,12 A3.5,3.5 0 1 0 15.5,12 A3.5,3.5 0 1 0 8.5,12 Z", "M12,3.75 V5.5 M12,18.5 V20.25 M3.75,12 H5.5 M18.5,12 H20.25 M6.2,6.2 L7.4,7.4 M16.6,16.6 L17.8,17.8 M6.2,17.8 L7.4,16.6 M16.6,7.4 L17.8,6.2")
    "cor" -> listOf("M12,4.25 C9,8 6.25,10.9 6.25,14 A5.75,5.75 0 0 0 17.75,14 C17.75,10.9 15,8 12,4.25 Z", "M9.25,14.25 A2.75,2.75 0 0 0 11.75,17")
    "looks" -> listOf("M4.5,9.5 A5,5 0 1 0 14.5,9.5 A5,5 0 1 0 4.5,9.5 Z", "M9.5,14.5 A5,5 0 1 0 19.5,14.5 A5,5 0 1 0 9.5,14.5 Z")
    "apagar" -> listOf("M9.5,18.5 L4.9,13.9 A1.5,1.5 0 0 1 4.9,11.8 L12.3,4.9 A1.5,1.5 0 0 1 14.4,4.9 L18.9,9.4 A1.5,1.5 0 0 1 18.9,11.5 L11.8,18.5 Z", "M8.5,8.5 L15.3,15.2", "M8,19.5 H19.5")
    "pincel" -> listOf("M19.25,4.75 C15,6.5 10.5,10.75 9,13.5 L10.75,15.25 C13.5,13.75 17.5,9 19.25,4.75 Z", "M8.25,14.5 C6.25,14.5 5.75,16.25 5.5,17.5 C5.35,18.4 4.75,18.9 4.25,19.25 C7,19.75 10,19 10,16.5")
    "fio" -> listOf("M4.5,18.5 C9,18.5 15,10.5 19.5,5.5", "M4,18.5 A.9,.9 0 1 0 5.8,18.5 A.9,.9 0 1 0 4,18.5 Z", "M18.4,5.6 A.9,.9 0 1 0 20.2,5.6 A.9,.9 0 1 0 18.4,5.6 Z")
    "fechar" -> listOf("M6.5,6.5 L17.5,17.5", "M17.5,6.5 L6.5,17.5")
    "abaixo" -> listOf("M6,9.5 L12,15.5 L18,9.5")
    "pasta" -> listOf("M3.75,7.25 A1.5,1.5 0 0 1 5.25,5.75 H9 L11,8 H18.75 A1.5,1.5 0 0 1 20.25,9.5 V16.75 A1.5,1.5 0 0 1 18.75,18.25 H5.25 A1.5,1.5 0 0 1 3.75,16.75 Z")
    "video" -> listOf("M5.5,6 H14 A1.75,1.75 0 0 1 15.75,7.75 V16.25 A1.75,1.75 0 0 1 14,18 H5.5 A1.75,1.75 0 0 1 3.75,16.25 V7.75 A1.75,1.75 0 0 1 5.5,6 Z", "M15.75,10.75 L20.25,8 V16 L15.75,13.25")
    "tocar" -> listOf("M8,5.5 L18.5,12 L8,18.5 Z")
    "pausar" -> listOf("M8.5,5.5 V18.5", "M15.5,5.5 V18.5")
    "tesoura" -> listOf("M8.9,8.6 L19,17.5", "M8.9,15.4 L19,6.5", "M4.25,7 A2.5,2.5 0 1 0 9.25,7 A2.5,2.5 0 1 0 4.25,7 Z", "M4.25,17 A2.5,2.5 0 1 0 9.25,17 A2.5,2.5 0 1 0 4.25,17 Z")
    "texto" -> listOf("M5.5,8 V5.5 H18.5 V8", "M12,5.5 V18.5", "M9.5,18.5 H14.5")
    "musica" -> listOf("M9.25,17 V6.25 L18.75,4.5 V15.25", "M4.75,17 A2.25,2.25 0 1 0 9.25,17 A2.25,2.25 0 1 0 4.75,17 Z", "M14.25,15.25 A2.25,2.25 0 1 0 18.75,15.25 A2.25,2.25 0 1 0 14.25,15.25 Z")
    "duplicar" -> listOf("M9.5,8.5 H17.75 A1.5,1.5 0 0 1 19.25,10 V18.25 A1.5,1.5 0 0 1 17.75,19.75 H9.5 A1.5,1.5 0 0 1 8,18.25 V10 A1.5,1.5 0 0 1 9.5,8.5 Z", "M5,15.5 V6.25 A1.5,1.5 0 0 1 6.5,4.75 H15.5")
    "lixo" -> listOf("M5,7 H19", "M9.5,7 V4.75 H14.5 V7", "M6.75,7 L7.6,18 A1.5,1.5 0 0 0 9.1,19.5 H14.9 A1.5,1.5 0 0 0 16.4,18 L17.25,7", "M10.25,10.5 V16 M13.75,10.5 V16")
    "velocidade" -> listOf("M5.6,17.5 A8,8 0 1 1 18.4,17.5", "M12,13.5 L15.5,9", "M11,13.5 A1,1 0 1 0 13,13.5 A1,1 0 1 0 11,13.5 Z")
    "volume" -> listOf("M4.5,9.75 H7.5 L11.5,6 V18 L7.5,14.25 H4.5 Z", "M14.5,9.25 A4,4 0 0 1 14.5,14.75", "M17,6.75 A7.5,7.5 0 0 1 17,17.25")
    "passagem" -> listOf("M4.5,6 L10.5,12 L4.5,18 Z", "M19.5,6 L13.5,12 L19.5,18 Z")
    "encher" -> listOf("M4.75,9 V4.75 H9", "M15,4.75 H19.25 V9", "M19.25,15 V19.25 H15", "M9,19.25 H4.75 V15")
    "suavizar" -> listOf("M4,18 L9.5,7 H14.5 L20,18", "M4,18 H20")
    "lapis" -> listOf("M5,19 L5.8,15 L15.5,5.3 A1.4,1.4 0 0 1 17.5,5.3 L18.7,6.5 A1.4,1.4 0 0 1 18.7,8.5 L9,18.2 Z")
    "letra" -> listOf("M4,18 L8.5,6.5 L13,18 M5.7,14 H11.3", "M14.5,18 L17.25,11 L20,18 M15.4,15.8 H19.1")
    "todos" -> listOf("M4.5,12.5 L8,16 L15,8.5", "M11.5,15.5 L12,16 L19.5,8.5")
    "mais" -> listOf("M12,5.25 V18.75", "M5.25,12 H18.75")
    "efeito" -> listOf("M12,4 L13.9,10.1 L20,12 L13.9,13.9 L12,20 L10.1,13.9 L4,12 L10.1,10.1 Z")
    "girar" -> listOf("M18.75,12 A6.75,6.75 0 1 1 15.4,6.2", "M15.75,2.9 V6.4 H12.2")
    "espelhar" -> listOf("M12,4 V20", "M9,7.5 L4,16.5 H9 Z", "M15,7.5 L20,16.5 H15 Z")
    "contorno" -> listOf("M12,5 C16.5,5 20,7.25 20,10.25 C20,13.5 16.5,15.5 12,15.5 C7.5,15.5 4,13.5 4,10.25 C4,7.25 7.5,5 12,5 Z", "M8,15 C6.5,16 6.75,18 8.25,18 C9.75,18 10,19.25 9,20.25")
    "pontos" -> listOf("M12,5.5 V5.6", "M12,12 V12.1", "M12,18.5 V18.6")
    "compartilhar" -> listOf("M14,5 L19.5,10.5 L14,16 V12.75 C9.5,12.75 6.75,14 4.5,17.5 C5,12.5 8,8.5 14,8.25 Z")
    "dial" -> listOf("M7,12 A5,5 0 1 0 17,12 A5,5 0 1 0 7,12 Z", "M12,9.5 V12", "M12,3.25 V4.5 M12,19.5 V20.75 M3.25,12 H4.5 M19.5,12 H20.75 M5.8,5.8 L6.7,6.7 M17.3,17.3 L18.2,18.2 M5.8,18.2 L6.7,17.3 M17.3,6.7 L18.2,5.8")
    "proporcao" -> listOf("M5.5,5.5 H18.5 A1.25,1.25 0 0 1 19.75,6.75 V17.25 A1.25,1.25 0 0 1 18.5,18.5 H5.5 A1.25,1.25 0 0 1 4.25,17.25 V6.75 A1.25,1.25 0 0 1 5.5,5.5 Z", "M13.5,8.5 H16.5 V11.5 M16.5,8.5 L13.5,11.5", "M10.5,15.5 H7.5 V12.5 M7.5,15.5 L10.5,12.5")
    "endireitar" -> listOf("M6,8 L16.5,5.25 L18.5,15.5 L8,18.5 Z", "M3.5,12 H20.5")
    "exposicao" -> listOf("M8.5,12 A3.5,3.5 0 1 0 15.5,12 A3.5,3.5 0 1 0 8.5,12 Z", "M12,3.75 V5.5 M12,18.5 V20.25 M3.75,12 H5.5 M18.5,12 H20.25 M6.2,6.2 L7.4,7.4 M16.6,16.6 L17.8,17.8 M6.2,17.8 L7.4,16.6 M16.6,7.4 L17.8,6.2")
    "contraste" -> listOf("M4.25,12 A7.75,7.75 0 1 0 19.75,12 A7.75,7.75 0 1 0 4.25,12 Z", "M12,4.25 V19.75", "M12,8 H18.5 M12,12 H19.7 M12,16 H18.5")
    "realces" -> listOf("M4.25,12 A7.75,7.75 0 1 0 19.75,12 A7.75,7.75 0 1 0 4.25,12 Z", "M6.75,8 L10,5.5 M5.5,12 L13.5,5 M7,14.5 L16.5,6.5")
    "sombras" -> listOf("M4.25,12 A7.75,7.75 0 1 0 19.75,12 A7.75,7.75 0 1 0 4.25,12 Z", "M17.25,16 L14,18.5 M18.5,12 L10.5,19 M17,9.5 L7.5,17.5")
    "brancos" -> listOf("M6,5 H18 A1,1 0 0 1 19,6 V18 A1,1 0 0 1 18,19 H6 A1,1 0 0 1 5,18 V6 A1,1 0 0 1 6,5 Z", "M12,8.5 V15.5 M8.5,12 H15.5")
    "pretos" -> listOf("M6,5 H18 A1,1 0 0 1 19,6 V18 A1,1 0 0 1 18,19 H6 A1,1 0 0 1 5,18 V6 A1,1 0 0 1 6,5 Z", "M8.5,12 H15.5")
    "temperatura" -> listOf("M9.75,13.5 V6.25 A2.25,2.25 0 0 1 14.25,6.25 V13.5 A4,4 0 1 1 9.75,13.5 Z", "M12,9 V16")
    "matiz" -> listOf("M12,4.25 C9,8 6.25,10.9 6.25,14 A5.75,5.75 0 0 0 17.75,14 C17.75,10.9 15,8 12,4.25 Z", "M9.25,14.25 A2.75,2.75 0 0 0 11.75,17")
    "saturacao" -> listOf("M12,4.25 C9,8 6.25,10.9 6.25,14 A5.75,5.75 0 0 0 17.75,14 C17.75,10.9 15,8 12,4.25 Z", "M12,8.5 V19.5 M12,11.5 H16 M12,15 H17.4")
    "vibracao" -> listOf("M4,14 L7,9 L10,16 L13.5,7 L16.5,15 L20,10")
    "textura" -> listOf("M5,8 C7,6 9,10 12,8 C15,6 17,10 19,8", "M5,12 C7,10 9,14 12,12 C15,10 17,14 19,12", "M5,16 C7,14 9,18 12,16 C15,14 17,18 19,16")
    "claridade" -> listOf("M12,4.5 L19.5,12 L12,19.5 L4.5,12 Z", "M12,8.5 L15.5,12 L12,15.5 L8.5,12 Z")
    "nevoa" -> listOf("M4.5,8 H15 M18,8 H19.5", "M4.5,12 H7 M10,12 H19.5", "M4.5,16 H13 M16,16 H19.5")
    "nitidez" -> listOf("M12,5 L19.5,18.5 H4.5 Z", "M12,9 V18.5")
    "ruido" -> listOf("M6,7 V7.1 M12,6 V6.1 M18,7.5 V7.6 M8.5,12 V12.1 M15,11.5 V11.6 M5.5,17 V17.1 M12,17.5 V17.6 M18.5,16.5 V16.6")
    "vinheta" -> listOf("M5.5,5.5 H18.5 A1.25,1.25 0 0 1 19.75,6.75 V17.25 A1.25,1.25 0 0 1 18.5,18.5 H5.5 A1.25,1.25 0 0 1 4.25,17.25 V6.75 A1.25,1.25 0 0 1 5.5,5.5 Z", "M7.5,12 A4.5,4 0 1 0 16.5,12 A4.5,4 0 1 0 7.5,12 Z")
    "grao" -> listOf("M5.5,5.5 H18.5 V18.5 H5.5 Z", "M9,9 V9.1 M13,8.5 V8.6 M16,11 V11.1 M10.5,12.5 V12.6 M14,14.5 V14.6 M8.5,15.5 V15.6")
    else -> emptyList()
}
