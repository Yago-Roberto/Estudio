// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "com.estudio.yrrc"
    compileSdk {
        version = release(37) { minorApiLevel = 1 }
    }

    defaultConfig {
        applicationId = "com.estudio.yrrc"
        minSdk = 31
        targetSdk = 37
        versionCode = 3
        versionName = "0.3.0"
        // o motor é compilado só para arm64: scripts/ponte-android.sh
        ndk { abiFilters += "arm64-v8a" }
    }

    // Chave fixa do release: o CI monta o arquivo a partir dos secrets ASSINATURA_* do GitHub (ver o README).
    // Sem eles, o APK de release sai sem assinatura.
    val chave = System.getenv("ASSINATURA_ARQUIVO")?.let { file(it) }?.takeIf { it.exists() }
    signingConfigs {
        if (chave != null) {
            create("release") {
                storeFile = chave
                storePassword = System.getenv("ASSINATURA_SENHA")
                keyAlias = System.getenv("ASSINATURA_ALIAS")
                // o CI passa a variável vazia quando o secret não existe; aí vale a senha do arquivo
                keyPassword = System.getenv("ASSINATURA_SENHA_CHAVE")?.takeIf { it.isNotEmpty() } ?: System.getenv("ASSINATURA_SENHA")
            }
        }
    }

    buildTypes {
        debug {
            applicationIdSuffix = ".debug"
            // É este o APK instalado no celular: em modo de depuração o Android roda o código bem mais devagar.
            // Para depurar no Android Studio, troque para true.
            isDebuggable = false
            // O R8 tira o código que o app não usa. Os testes do aparelho mexem por dentro do app, então rodam sem ele: -PsemR8
            isMinifyEnabled = !providers.gradleProperty("semR8").isPresent
            isShrinkResources = isMinifyEnabled
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
        release {
            if (chave != null) signingConfig = signingConfigs.getByName("release")
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures { compose = true }
    testOptions { unitTests.isIncludeAndroidResources = true }
}

// Os testes de tela rodam no computador com o motor de verdade, compilado para ele: cargo build --profile teste -p ponte
tasks.withType<Test>().configureEach {
    systemProperty("java.library.path", rootProject.file("../target/teste").absolutePath)
    systemProperty("estudio.fotos", System.getenv("ESTUDIO_FOTOS") ?: "")
    systemProperty("estudio.prints", System.getenv("ESTUDIO_PRINTS") ?: "")
    maxHeapSize = "3g"
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.foundation)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.window)
    implementation(libs.androidx.media3.transformer)
    implementation(libs.androidx.media3.effect)
    implementation(libs.androidx.media3.exoplayer)

    testImplementation(libs.junit)
    testImplementation(libs.androidx.window.testing)
    testImplementation(libs.robolectric)
    testImplementation(platform(libs.androidx.compose.bom))
    testImplementation(libs.androidx.compose.ui.test)
    debugImplementation(libs.androidx.compose.ui.test.manifest)
}
