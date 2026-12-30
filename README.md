# NitroPaint Ultra Lite 0.4

Editor de desenho com pincel, borracha, formas, texto, conta-gotas, recorte e redimensionamento. Abre e salva PNG, JPEG e BMP.

## Download e execução

[Baixar o pacote para Linux x86-64](https://github.com/FelipeSeiji/nitropaint-ultra-lite/releases/download/v0.4/NitroPaint-0.4-Rust-linux-x86_64.tar.gz)

```sh
tar -xzf NitroPaint-0.4-Rust-linux-x86_64.tar.gz
cd NitroPaint-Rust
./nitropaint
```

## Requisitos

Editor para Linux x86-64, Rust sem std. Execute `./nitropaint` ou `./nitropaint imagem.png` em uma sessão X11 ou XWayland com profundidade de 24 bits. Nenhum serviço em segundo plano. Para recompilar, rode `./build.sh` com rustc e o linker C instalados. A compilação foi testada com rustc 1.101.0.

O programa usa libc e Xlib dinamicamente. Para abrir e salvar, usa GdkPixbuf. O texto usa Cairo. Esses dois últimos são carregados em processos temporários. KDialog oferece o seletor de arquivos e, se o executável não existir, o programa pede um caminho digitado. No Debian, os pacotes correspondentes são libx11-6, libgdk-pixbuf-2.0-0, libcairo2 e kdialog.

## Uso

- Ctrl+N cria uma tela. Ctrl+O abre. Ctrl+S salva. Ctrl+Shift+S salva como. Indique a extensão .png, .jpg, .jpeg ou .bmp.
- Ctrl+Z desfaz. Ctrl+Y ou Ctrl+Shift+Z refaz. Esc cancela um traço ou diálogo.
- Clique na amostra ao lado de Cor para digitar #RRGGBB. Clique no valor em px para mudar o tamanho. Colchetes também ajustam o pincel.
- Texto usa o tamanho selecionado. Para começar, experimente 32 px. A entrada de texto é simples, sem suporte completo a métodos de composição ou colagem.
- Arraste para recortar. Preencher vale para retângulos e elipses. A borracha pinta de branco. PNG preserva o canal alfa. JPEG e BMP usam fundo branco.
- Use a roda para zoom e as setas para navegar. Dimensoes aceita, por exemplo, 800x600. O redimensionamento é por vizinho mais próximo.
- Limites de 16 megapixels e 12000 px por lado. Recomendável janela de pelo menos 820 × 360.

## Memória

A tela usa ARGB invertido em páginas anônimas. Branco opaco corresponde a zero e as páginas só são materializadas quando escritas. A exibição reutiliza uma faixa de 4 linhas. A máscara de trabalho é descartada após o traço. O histórico usa sequências de diferenças XOR ou troca de imagens para transformações e edições densas. Guarda até 30 ações com orçamento de 24 MiB de dados, preservando a última ação mesmo se ela sozinha exceder o orçamento. Uma imagem totalmente preenchida usa cerca de 4 bytes por pixel, além da interface, das áreas temporárias e do histórico.

A versão 0.4 compacta blocos de 1024 pixels que contêm até oito sequências de cores consecutivas. Cada bloco compactado ocupa 64 bytes de dados em vez de 4096. Blocos mais complexos continuam em ARGB. A memória do processo inclui ainda a interface, bibliotecas, histórico e estruturas de controle. Durante uma edição, os blocos modificados podem ocupar temporariamente seu tamanho original.

Medições em KiB de PSS pelo /proc/PID/smaps_rollup em Xvfb, com tela de 960 × 540. Pincel de 5 px, linhas horizontais de x=10 a 700 com espaçamento de 15 px. Uma execução por versão, exceto pelo teste de pincel largo.

| Cenário | 0.3 | 0.4 |
|---|---:|---:|
| Em branco | 369 | 371 |
| 1 traço | 389 | 379 |
| 10 traços | 597 | 395 |
| 30 traços | 1033 | 419 |
| Após desfazer os 30 traços | 418 | 481 |
| PNG com ruído aleatório | 2407 | 2413 |
| 12 traços de 160 px e salvamento | 2241 | 1823 |

No teste com pincel de 160 px, a mediana de três rodadas passou de 165 para 186 ms. As imagens resultantes foram idênticas pixel a pixel. A versão 0.4 prioriza memória durante o desenho e pode demorar mais para processar pincéis largos.

PSS divide páginas compartilhadas entre processos. RSS contabiliza todas as páginas residentes mapeadas pelo editor. Nenhum dos dois inclui o servidor gráfico, o seletor de arquivos nem picos nos subprocessos temporários. Os números variam com o sistema e as bibliotecas compartilhadas. Nos testes automatizados de arquivo, o seletor foi substituído por respostas programadas.

Para repetir os quatro primeiros cenários da versão Rust, execute `./medir.sh`. Esse teste opcional requer Xvfb, xwininfo e Python 3. O aplicativo não usa Python.
