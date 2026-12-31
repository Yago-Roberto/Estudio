# Estúdio (nome provisório)

Editor de fotos para Android e Windows, grátis e sem internet: ajustes, looks, corte e apagador de objetos.
A edição de vídeo e áudio é a próxima etapa.

- `nucleo/`: o motor em Rust, sobre o LightCraft (MIT/Apache-2.0), usado pelos dois apps.
- `windows/`: o app de Windows (egui).
- `ponte/`: liga o motor ao Android por JNI.
- `android/`: o app de Android (Kotlin e Compose).

O Android arruma a tela pelo tamanho da janela e pela dobra (`Arranjo.kt`): celular em pé e deitado, tablet com
painel lateral, dobrável aberto e meio aberto.

## Compilar

    cargo build --release -p estudio --target x86_64-pc-windows-gnu
    scripts/ponte-android.sh && (cd android && ./gradlew assembleDebug)

## Testar

    cargo test --release -p nucleo
    cargo build --profile teste -p ponte && (cd android && ./gradlew testDebugUnitTest)
