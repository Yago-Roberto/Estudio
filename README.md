# Estúdio (nome provisório)

Editor de fotos e de vídeo para Android e Windows, grátis e sem internet.

- Fotos, modo Simples: ajustes, looks, corte e apagador de objetos.
- Fotos, modo Pro (botão "Pro" no alto): histograma e forma de onda; curva de tons; mistura e gradação de
  cores; nitidez e ruído; correção de lente; efeitos; desfoque de lente; perspectiva; molduras e textos. Máscaras de
  assunto, céu, objeto, pele, pincel, linear, radial, cor e luminância.
- Presets: guarda os ajustes com um nome e aplica em outra foto. As máscaras de assunto e de céu são procuradas de novo na
  foto nova; o corte, os trechos apagados e o que foi pintado à mão não vão junto.
- Vídeo: fila de vídeos e fotos, faixas de som e de texto, dividir, aparar, reordenar, velocidade, volume, subida e
  descida do som, passagem pelo preto, cor e looks, formatos de tela, desfazer, e MP4 em 720p, 1080p ou 4K.

Ainda não há fusão entre clipes, imagem sobre imagem, estabilização nem modo Pro no vídeo. Vídeo HDR é convertido para
SDR no Android.

O assunto da foto é achado no próprio aparelho, com a rede U²-Net pequena (Apache-2.0), convertida por
`scripts/modelo.py` para `nucleo/modelo/`.

Menus e janelas são de vidro fosco, como na One UI (`Vidro.kt` e `vidro.rs`), e o fundo dos editores tem um brilho com a
cor da imagem (`Brilho.kt` e `brilho.rs`).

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
