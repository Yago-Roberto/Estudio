# Estúdio (nome provisório)

Editor de fotos e de vídeo para Android e Windows, grátis e sem internet.

- Fotos: ajustes, looks, corte e apagador de objetos.
- Vídeo: fila de vídeos e fotos, faixas de som e de texto, dividir, aparar, reordenar, velocidade, volume, subida e
  descida do som, passagem pelo preto, cor e looks, formatos de tela, desfazer, e MP4 em 720p, 1080p ou 4K.

Ainda não há fusão entre clipes, imagem sobre imagem nem estabilização. Vídeo HDR é convertido para SDR no Android.

O editor de fotos de hoje é o modo Simples. O modo Pro é a próxima etapa, com o Brightloom como referência: histograma e forma de onda, curva de tons
(RGB, por canal e paramétrica), mistura de cores, gradação de cores, nitidez e ruído completos, correção de lente,
efeitos (vinheta, grão, brilho difuso, luz vazada, desfoque), máscaras (pincel, linear, radial, céu, pessoa, luminância,
cor, pele, objeto, fundo desfocado), perspectiva, moldura e texto.

- `nucleo/`: o motor em Rust, sobre o LightCraft (MIT/Apache-2.0), usado pelos dois apps. A montagem do
  vídeo (`filme.rs`) e a tabela de cor (`lut.rs`) também ficam aqui, para os dois apps darem o mesmo resultado.
- `cinema/`: toca e exporta o vídeo no Windows, sobre o FilmCraft (MIT/Apache-2.0). No Android é o Media3.
- `windows/`: o app de Windows (egui).
- `ponte/`: liga o motor ao Android por JNI.
- `android/`: o app de Android (Kotlin e Compose).

O Android arruma a tela pelo tamanho da janela e pela dobra (`Arranjo.kt`): celular em pé e deitado, tablet com
painel lateral, dobrável aberto e meio aberto.

## Compilar

    cargo build --release -p estudio --target x86_64-pc-windows-gnu
    scripts/ponte-android.sh && (cd android && ./gradlew assembleDebug)

## Testar

    cargo test --release -p nucleo -p cinema      # o cinema pede ffmpeg e ffprobe para criar e conferir os arquivos
    cargo build --profile teste -p ponte && (cd android && ./gradlew testDebugUnitTest)

O tocador e o exportador do Android usam os codecs do aparelho: só dá para testar em um celular de verdade.
