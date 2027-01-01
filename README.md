<p align="center"><img src="docs/imagens/capa.jpg" width="100%" alt="Charmillion: um camaleão colorido enrolado"></p>

<h1 align="center">Charmillion</h1>
<p align="center">Seu Windows, do seu jeito: barra, temas, widgets e central de controle para o Windows 11.</p>
<p align="center"><b><a href="https://github.com/leovonzroberto-commits/charmillion/releases/latest">Baixar a versão mais recente</a></b></p>

> **Baseado no [Smooth](https://github.com/fursonek/smooth), de fursonek e colaboradores.**
> O Charmillion é uma versão modificada do Smooth 0.6.0, feita desde 28/12/2026. É um projeto independente:
> não é o Smooth oficial, e os problemas daqui devem ser relatados aqui, não lá.

> **Versão de teste.** Ele toma o lugar da barra de tarefas e ainda foi testado em poucos computadores.
> Ao fechar o programa, a barra do Windows volta.

## Como instalar

Precisa de **Windows 11 de 64 bits**.

<p align="center"><a href="https://github.com/leovonzroberto-commits/charmillion/blob/midia/como-instalar.mp4"><img src="https://github.com/leovonzroberto-commits/charmillion/raw/midia/como-instalar.gif" width="100%" alt="Passo a passo: baixar o zip, extrair, abrir o Instalar Charmillion, passar pelo aviso azul e clicar em Instalar"></a></p>
<p align="center"><b><a href="https://github.com/leovonzroberto-commits/charmillion/blob/midia/como-instalar.mp4">Ver o vídeo com som</a></b> (1min11, telas ilustradas)</p>

1. Baixe o `Charmillion.zip` em [Releases](https://github.com/leovonzroberto-commits/charmillion/releases/latest).
2. Botão direito no arquivo, **Extrair tudo**.
3. Abra **Instalar Charmillion**. Não pede senha de administrador.

O Windows pode mostrar um aviso azul, porque o programa não tem assinatura digital paga. Se você confia no projeto, clique em
**Mais informações** e **Executar assim mesmo**. O código está todo aqui para quem quiser conferir ou compilar.

Só quer experimentar? Abra **1 TESTAR**: ele roda ao lado da barra do Windows, sem instalar. Para sair, **2 FECHAR**.

## O que ele faz

- **Temas:** um clique troca o fundo, as cores e o estilo da barra. Tem até um no estilo do Windows, claro e escuro.
- **Barra:** vários modelos, e você pode montar a sua.
- **Central de controle:** 25 modelos, com modos de energia, luz noturna e modo avião.
- **Widgets e pastas** na área de trabalho, do tamanho que você quiser.
- **Arquivos, Mapa das janelas e Espiar** com a barra de espaço.
- **Copiar texto da tela** (Ctrl+Alt+T), **gravar a tela** (Ctrl+Alt+G) e **prints com anotações** (Ctrl+Alt+P).
- **Textos prontos:** digite um atalho e entra o texto todo.
- **Fotos e PDFs:** juntar, diminuir e converter.
- **Comando de voz** em português e **limites de IA** num widget.
- **Atualizações** dentro do programa, em Configurações, Sobre.

## Imagens

As imagens são ilustrativas, desenhadas com as medidas e cores do programa.

![Temas](docs/imagens/temas.jpg)
![Tema Clássico, claro e escuro](docs/imagens/classico.jpg)
![Modelos da central de controle](docs/imagens/centrais.jpg)
![Widgets](docs/imagens/widgets.jpg)

<details><summary>Modelos de barra</summary>

![Modelos de barra](docs/imagens/barras.jpg)

</details>

## Privacidade

Não há conta nem rastreamento. Suas configurações ficam em `%LOCALAPPDATA%\Charmillion`. O programa só usa a internet para o que você
liga ou pede (clima, cotação, agendas, limites de IA) e para ver no GitHub, a cada seis horas, se há versão nova. Isso você desliga em
Configurações, Sobre. O comando de voz usa o reconhecimento do Windows, que pode enviar o
áudio para a Microsoft.

## Achou um problema?

Abra o **3 RELATORIO DE ERRO** e conte o que aconteceu em
[Issues](https://github.com/leovonzroberto-commits/charmillion/issues). Antes de colar o relatório, veja se não há nada pessoal nele.

## Para quem programa

Rust 1.90 ou mais novo:

```
cargo build --release -p smooth-shell
```

O programa sai em `target/release/charmillion.exe`. Os nomes internos dos módulos (`smooth-shell`, `smooth-core`) continuam os do projeto
original. As notas de cada versão ficam em [crates/core/src/notas.md](crates/core/src/notas.md), e os textos originais do Smooth em
[docs](docs).

## Licença

[GPL-3.0](LICENSE), a mesma do [Smooth](https://github.com/fursonek/smooth). Você pode usar, mudar e distribuir, desde que mantenha a
mesma licença, os créditos e o código aberto. Sem garantia de qualquer tipo. Projeto independente, sem ligação com a Microsoft.
