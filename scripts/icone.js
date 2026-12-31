// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Yago Roberto Reis Costa
// Gera o ícone do app para o Android e o Windows: rolo de cinema com a ponta do filme translúcida, no estilo da One UI.
// Uso: node scripts/icone.js (precisa do Playwright e do ImageMagick)
const { chromium } = require('playwright'), fs = require('fs'), { execFileSync } = require('child_process'), os = require('os'), path = require('path')
process.chdir(path.join(__dirname, '..'))
const n = v => +v.toFixed(2)
const circulo = (x, y, r) => `M${n(x - r)},${n(y)}a${r},${r} 0 1,0 ${2 * r},0a${r},${r} 0 1,0 ${-2 * r},0z`

// Grade de 108, com a parte visível de 18 a 90. O conjunto fica no meio dela.
const [X, Y, R] = [51, 54, 21]
let rolo = circulo(X, Y, R) + circulo(X, Y, 2.4)
for (let k = 0; k < 5; k++) { const a = (-90 + 72 * k) * Math.PI / 180; rolo += circulo(X + 12 * Math.cos(a), Y + 12 * Math.sin(a), 5) }
const baixo = Y + R, cima = baixo - 10.5, fim = 78.5
const beira = y => X + Math.sqrt(R * R - (y - Y) ** 2)
let filme = `M${n(beira(cima))},${cima}H${fim - 2.4}a2.4,2.4 0 0,1 2.4,2.4V${n(baixo - 2.4)}a2.4,2.4 0 0,1 -2.4,2.4H${X}A${R},${R} 0 0,0 ${n(beira(cima))},${cima}z`
for (const [y, xs] of [[cima + 1.6, [73.2]], [baixo - 3.6, [64.4, 68.8, 73.2]]]) for (const x of xs) filme += `M${x},${n(y)}h2.6v2h-2.6z`

const CIMA = '#8374FF', BAIXO = '#3D22C4'
const frente = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 108 108">
<defs>
<filter id="q" x="-30%" y="-30%" width="160%" height="170%" color-interpolation-filters="sRGB"><feDropShadow dx="0" dy="1.5" stdDeviation="2.1" flood-color="#1B0A78" flood-opacity="0.36"/></filter>
<filter id="i" x="-20%" y="-20%" width="140%" height="140%" color-interpolation-filters="sRGB">
<feOffset in="SourceAlpha" dy="-1" result="o"/><feGaussianBlur in="o" stdDeviation="1.3" result="b"/><feComposite in="SourceAlpha" in2="b" operator="out" result="c"/>
<feFlood flood-color="#5B45E0" flood-opacity="0.6"/><feComposite in2="c" operator="in"/>
</filter>
</defs>
<path d="${filme}" fill="#fff" fill-opacity="0.5" fill-rule="evenodd"/>
<g filter="url(#q)"><path d="${rolo}" fill="#fff" fill-rule="evenodd"/></g>
<g filter="url(#i)"><path d="${rolo}" fill="#fff" fill-rule="evenodd"/></g>
</svg>`
fs.mkdirSync('icone', { recursive: true })
fs.writeFileSync('icone/frente.svg', '<!-- SPDX-License-Identifier: Apache-2.0. Gerado por scripts/icone.js -->\n' + frente + '\n')

const res = 'android/app/src/main/res/', cab = `<?xml version="1.0" encoding="utf-8"?>\n<!-- Gerado por scripts/icone.js -->\n`
const vetor = (extra, corpo) => `${cab}<vector xmlns:android="http://schemas.android.com/apk/res/android"${extra}\n    android:width="108dp" android:height="108dp" android:viewportWidth="108" android:viewportHeight="108">\n${corpo}</vector>\n`
fs.writeFileSync(res + 'drawable/ic_fundo.xml', vetor(' xmlns:aapt="http://schemas.android.com/aapt"', `    <path android:pathData="M0,0h108v108h-108z">
        <aapt:attr name="android:fillColor"><gradient android:type="linear" android:startX="54" android:startY="18" android:endX="54" android:endY="90" android:startColor="${CIMA}" android:endColor="${BAIXO}" /></aapt:attr>
    </path>\n`))
fs.writeFileSync(res + 'drawable/ic_silhueta.xml', vetor('', `    <path android:fillColor="#FF000000" android:fillAlpha="0.5" android:fillType="evenOdd" android:pathData="${filme}" />
    <path android:fillColor="#FF000000" android:fillType="evenOdd" android:pathData="${rolo}" />\n`))

// a forma dos ícones da One UI: um quadrado de lados levemente curvos
let forma = ''
for (let k = 0; k < 360; k++) {
  const a = k * Math.PI / 180, e = v => Math.sign(v) * Math.abs(v) ** (2 / 3.5)
  forma += `${k ? 'L' : 'M'}${n(54 + 36 * e(Math.cos(a)))},${n(54 + 36 * e(Math.sin(a)))}`
}
const inteiro = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="18 18 72 72"><defs><linearGradient id="f" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${CIMA}"/><stop offset="1" stop-color="${BAIXO}"/></linearGradient></defs><path d="${forma}z" fill="url(#f)"/>${frente.replace('<svg ', '<svg x="0" y="0" width="108" height="108" ')}</svg>`

;(async () => {
  const nav = await chromium.launch(), p = await nav.newPage(), tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'icone-'))
  const foto = async (svg, lado, arq) => {
    await p.setViewportSize({ width: lado, height: lado })
    await p.setContent(`<style>body{margin:0}body>svg{display:block;width:${lado}px;height:${lado}px}</style>${svg}`)
    await p.screenshot({ path: arq, omitBackground: true })
  }
  await foto(frente, 432, `${tmp}/frente.png`)
  execFileSync('convert', [`${tmp}/frente.png`, '-define', 'webp:lossless=true', res + 'drawable-nodpi/ic_frente.webp'])
  const lados = [16, 24, 32, 48, 64, 128, 256]
  for (const l of lados) await foto(inteiro, l, `${tmp}/${l}.png`)
  execFileSync('convert', [...lados.map(l => `${tmp}/${l}.png`), 'windows/icone/estudio.ico'])
  fs.copyFileSync(`${tmp}/256.png`, 'windows/icone/estudio.png')
  await nav.close()
  fs.rmSync(tmp, { recursive: true })
})()
