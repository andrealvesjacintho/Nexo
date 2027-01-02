<div align="center">
  <img src="recursos/logo/nexo.png" width="112" alt="Logo do Nexo">
  <h1>Nexo</h1>
  <p>Um quadro infinito para organizar pistas, conectar ideias e montar histórias.</p>
  <p><strong>Windows e Linux x64</strong> &nbsp;·&nbsp; Português brasileiro &nbsp;·&nbsp; Salvamento local</p>
  <p><a href="https://github.com/andrealvesjacintho/Nexo/releases/latest"><strong>Baixar Nexo</strong></a> &nbsp; · &nbsp; <a href="#ferramentas">Ferramentas</a> &nbsp; · &nbsp; <a href="#atalhos">Atalhos</a> &nbsp; · &nbsp; <a href="#arquivos-e-backup">Backup</a></p>
</div>

## Baixar e abrir

**2.1.0 · Overhaul** — No Windows, abra as configurações para ativar **Cursor personalizado**. Clique no ícone ao lado do interruptor para escolher a forma e a cor. Use **Animações** para ligar ou desligar as transições.

Na [versão mais recente](https://github.com/andrealvesjacintho/Nexo/releases/latest), escolha **um** dos quatro pacotes do **Nexo 2.1.0**. Os dois arquivos *Source code* são para quem quer o código-fonte.

| Seu sistema | Arquivo | Como começar |
| --- | --- | --- |
| Windows x64 · portátil | `Nexo-2.1.0.zip` | Extraia tudo em uma pasta gravável e abra `Nexo.exe`. |
| Windows x64 · instalador | `Nexo-2.1.0-Setup.exe` | Escolha uma pasta nova ou vazia. Abra o Nexo pelo menu Iniciar. |
| Debian 12 x64 ou compatível | `Nexo-2.1.0-amd64.deb` | Abra no instalador de aplicativos. É necessário GTK 4.8 ou superior. |
| Linux x86-64 · Flatpak | `Nexo-2.1.0-x86_64.flatpak` | Com o Flatpak disponível, abra o pacote e aceite o download da plataforma GNOME 50 se solicitado. |

> [!IMPORTANT]
> O GitHub Actions assina a procedência dos quatro pacotes, do `Nexo.exe` e de `SHA256SUMS.txt` em nome do repositório `andrealvesjacintho/Nexo`. Os executáveis do Windows continuam sem assinatura Authenticode e o [SmartScreen pode exibir um aviso](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation).

<details>
<summary><strong>Como conferir a procedência e o SHA-256</strong></summary>

**Procedência.** Com o [GitHub CLI](https://cli.github.com/manual/gh_attestation_verify) instalado e conectado, execute o comando na pasta do download. Troque o nome do ZIP pelo arquivo que você baixou.

```sh
gh attestation verify Nexo-2.1.0.zip --repo andrealvesjacintho/Nexo --signer-workflow andrealvesjacintho/Nexo/.github/workflows/validar-nativo.yml
```

Uma verificação bem-sucedida confirma que o fluxo de distribuição do Nexo assinou aquele arquivo. Para conferir a revisão exata, consulte o link da validação nas notas do release.

**Integridade.** Baixe também `SHA256SUMS.txt` no mesmo release. Compare a linha do seu pacote com o resultado do comando correspondente.

- Windows PowerShell — `Get-FileHash .\Nexo-2.1.0.zip -Algorithm SHA256`
- Linux — `sha256sum Nexo-2.1.0-amd64.deb`

Letras maiúsculas e minúsculas representam o mesmo valor. Se as somas forem diferentes, descarte a cópia.

</details>

## Primeiro quadro

**Ajuda interativa** — Clique em **?** à esquerda da nuvem ou pressione **F1** no Linux. O guia reúne 23 demonstrações com ícones em cinco categorias. Elas funcionam offline, mesmo com as dicas automáticas desligadas. **Esc** fecha a ajuda.

1. Abra o Nexo. No Windows, mantenha `nexo_config.ini` na pasta do executável.
2. Na biblioteca, clique em **+**. Arraste uma foto para o quadro ou cole com <kbd>Ctrl</kbd> + <kbd>V</kbd>. Pressione <kbd>N</kbd> e clique ao lado para escrever uma nota.
3. Saia da edição com <kbd>Esc</kbd>. Pressione <kbd>C</kbd>, clique na foto e depois na nota. Os pinos aparecem com a corda.

O Nexo salva as alterações automaticamente. Cada quadro é um arquivo `.nexo` com as imagens incorporadas. Você pode fechar o aplicativo e continuar de onde parou.

> [!TIP]
**Arrastar do Explorador** — Solte imagens no quadro ou na biblioteca para criar um quadro novo. Arraste arquivos `.nexo` ou backups `.zip` separadamente das imagens. Se houver nomes repetidos, decida quais cópias manter.

**Copiar uma foto** — Selecione uma imagem e use **Ctrl + C**. Outros aplicativos recebem a foto com o recorte. Ao colar no Nexo, as propriedades continuam editáveis.

> Perdeu o conteúdo de vista? **Ctrl + 3** enquadra o quadro inteiro. Para focar em uma pista, selecione-a e use **Ctrl + 2**.

## Ferramentas

Abra uma seção para ver os gestos e atalhos. As animações são as mesmas da ajuda do aplicativo. Quando uma tecla desce e as letras escurecem, mantenha-a pressionada até ela subir.

<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/selecionar_branco.png"><img src="recursos/icones/selecionar.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Seleção, camadas e grupos</strong></summary>

| Para… | Faça assim |
| --- | --- |
| Selecionar vários elementos | Pressione **V** e arraste uma caixa. **Shift + clique** inclui ou retira um item. |
| Editar em conjunto | Use a barra da seleção para trocar a cor. Notas e fotos têm troca coletiva de estilo. |
| Duplicar e posicionar | Segure **Alt** e arraste. Acrescente **Shift** para mover em um único eixo. |
| Mudar a ordem | **PgUp** sobe uma camada e **PgDn** desce entre cinco níveis. O nível inicial é 3. Pinos e cordas continuam por cima. |
| Agrupar ou desagrupar | Use **Ctrl + G** ou **Ctrl + Shift + G**. |
| Bloquear ou desbloquear | Use **Ctrl + L**. Para transformar um grupo, desbloqueie também os itens dentro dele. |

Arraste um canto do grupo para redimensioná-lo proporcionalmente. Os pinos e as cordas internas acompanham a escala. Use a alça circular para girar e segure **Shift** para avançar em passos de 15°.

| V · Selecionar | H · Mover o quadro |
| :---: | :---: |
| <img src="recursos/dicas/selecionar.gif" width="288" alt="Mover uma foto, puxar um canto e recortar a imagem"> | <img src="recursos/dicas/mover.gif" width="288" alt="Navegar pelo quadro sem mover os objetos entre si"> |

| Shift · Seleção múltipla | Ctrl + G · Agrupar |
| :---: | :---: |
| <img src="recursos/dicas/multiplos.gif" width="288" alt="Manter Shift pressionado durante dois cliques para incluir e retirar a foto da seleção"> | <img src="recursos/dicas/grupo.gif" width="288" alt="Pressionar Ctrl + G para agrupar a foto e a nota e arrastá-las juntas"> |

| PgUp e PgDn · Camadas |
| :---: |
| <img src="recursos/dicas/camadas.gif" width="288" alt="Usar PgUp para trazer a nota à frente da foto e PgDn para devolvê-la à camada anterior"> |

</details>

<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nota_branco.png"><img src="recursos/icones/nota.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Fotos, Polaroids e legendas</strong></summary>

- **Recortar** — Dê dois cliques na foto. Arraste as alças para ajustar os limites ou o interior do recorte para reposicioná-lo. Clique fora para confirmar.
- **Arredondar** — Selecione uma foto individualmente e arraste a bolinha do canto.
- **Criar uma Polaroid** — Clique nas duas setas abaixo da foto. A moldura ganha uma textura fina, um contorno discreto e uma faixa maior embaixo. Use o círculo de cor para personalizá-la.
- **Escrever uma legenda** — Dê dois cliques na faixa inferior. O texto começa em Segoe Print e se ajusta ao espaço disponível. Você pode formatar trechos como em um bloco de texto.

A foto mantém a proporção original. Ao voltar à visualização normal, os cantos arredondados reaparecem. A legenda fica guardada para a próxima vez que você ativar a moldura.

| Recortar | Criar uma Polaroid |
| :---: | :---: |
| <img src="recursos/dicas/recorte.gif" width="288" alt="Arrastar a alça e confirmar o recorte de uma foto"> | <img src="recursos/dicas/polaroid.gif" width="288" alt="Usar o botão de troca para aplicar a moldura"> |

| Arredondar os cantos |
| :---: |
| <img src="recursos/dicas/cantos.gif" width="288" alt="Arrastar a alça no canto superior esquerdo da imagem"> |

</details>

<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nexo_branco.png"><img src="recursos/icones/nexo.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Pinos e posições</strong></summary>

Pressione **P** para colocar um pino. Com **V**, clique no próprio pino para editar cor e tamanho ou arraste-o livremente. Durante o arraste, segure **Shift** para mostrar as nove posições. Solte o botão do mouse no ponto destacado e depois solte **Shift**.

Para adicionar **mais de um pino** à mesma foto, nota ou caixa de texto, clique em outros pontos sem sair do elemento. Ao afastar o ponteiro, o Nexo volta à ferramenta de seleção. Cada pino tem posição, cor, tamanho e conexões próprios. Arrastar um deles move apenas as cordas presas a ele.

**Dica** — Arraste o número do tamanho para a esquerda ou direita. Esse gesto também funciona em outros campos numéricos, como o tamanho da fonte.

| P · Adicionar pinos | Shift · Encaixar |
| :---: | :---: |
| <img src="recursos/dicas/pino.gif" width="288" alt="Colocar um segundo pino na nota e sair para voltar à seleção"> | <img src="recursos/dicas/encaixe.gif" width="288" alt="Arrastar o pino com Shift, observar o destaque mudar e soltá-lo no canto inferior direito"> |

</details>

<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/corda_branco.png"><img src="recursos/icones/corda.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Barbantes, linhas e setas</strong></summary>

| Ferramenta | Como usar |
| --- | --- |
| **C** · Corda | Clique na origem e no destino ou arraste entre os pinos. Se faltarem pinos, o Nexo os cria ao concluir. **Esc** cancela. Use as duas setas na barra da conexão para alternar entre barbante com física e linha simples. |
| **L** · Linha | Arraste entre dois pontos. Segure **Shift** para alinhar na horizontal ou vertical. Para curvar, solte e arraste a alça central com a própria ferramenta de linha. |
| **A** · Seta | Arraste as extremidades até as bordas dos elementos para prendê-las. Arraste a alça central para curvar. |

**Várias cordas de uma vez** — Pressione **C**, comece a arrastar em uma área vazia e cerque as origens. Clique uma vez no destino. Se os elementos já estiverem selecionados, basta pressionar **C** e clicar no destino. Por exemplo, dois blocos de texto podem ser ligados à mesma nota. Se o destino tiver vários pinos, o Nexo escolhe o mais próximo do ponteiro.

Para cortar uma conexão, selecione a corda e clique na tesoura ou pressione **Delete**.

**Linhas e setas** — Clique no centro da amostra da barra para alternar entre traço contínuo e tracejado. Clique em cada ponta para adicionar ou tirar a flecha daquele lado. Arrastar pelo corpo solta as pontas das bordas. Cada ferramenta lembra a última cor usada.

Ao curvar uma linha ou seta, a caixa de seleção acompanha a curva. Depois de criar uma seta, o Nexo volta à seleção. Ao concluir uma corda, afaste o ponteiro do destino para voltar à seleção. A ferramenta de linha continua ativa para desenhar em sequência.

| C · Conectar | C · Conectar por área |
| :---: | :---: |
| <img src="recursos/dicas/corda.gif" width="288" alt="Conectar duas notas ao pino mais próximo do clique"> | <img src="recursos/dicas/lote.gif" width="288" alt="Selecionar duas origens e ligá-las ao mesmo destino"> |

| L · Linha | A · Seta |
| :---: | :---: |
| <img src="recursos/dicas/linha.gif" width="288" alt="Traçar a linha com Shift, soltar e arrastar a alça central para curvar sem trocar de ferramenta"> | <img src="recursos/dicas/seta.gif" width="288" alt="Desenhar uma seta na direção do arraste"> |

| Religar uma corda | Prender à borda |
| :---: | :---: |
| <img src="recursos/dicas/religar.gif" width="288" alt="Mover a extremidade de uma corda para outro pino"> | <img src="recursos/dicas/bordas.gif" width="288" alt="Fixar uma seta à borda de uma nota e mover a nota"> |

</details>

<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nova_caneta_branco.png"><img src="recursos/icones/nova_caneta.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Texto, notas e desenho</strong></summary>

| Tecla | Ferramenta | Dica |
| --- | --- | --- |
| **T** | Texto | Clique para começar a digitar ou arraste para definir a largura. Selecione um trecho para alterar fonte, cor e estilo. |
| **N** | Nota | A fonte inicial é Segoe Print quando disponível. Use o botão de troca para alternar entre nota e folha pautada. Cada estilo guarda sua cor. |
| **B** | Caneta | Desenhe à mão livre com suavização do traço e ajuste a espessura na barra. |
| **Shift + B** | Marca-texto | Destaque um trecho sem esconder o que está por baixo. |
| **E** | Borracha | Toque em um traço para apagá-lo por inteiro. |

Selecione uma ou mais linhas e use o botão de alinhamento. **Enter** inicia um parágrafo. Use **☑** para criar uma lista de tarefas, marque a caixa com um clique e pressione Enter em um item vazio para encerrar a lista.

Use **Ctrl + Backspace** para apagar uma palavra e **Ctrl + Shift + ← / →** para selecionar por palavra. A borda esmaecida indica mais conteúdo. Afaste o zoom para ver uma representação leve das linhas.

Durante a edição, **Ctrl + Z** desfaz a digitação. Depois de sair com **Esc**, a edição inteira conta como uma ação do quadro. Segure **Ctrl** sobre um link para ver o cursor em forma de mão. Clique para abrir.

| T · Texto | N · Nota |
| :---: | :---: |
| <img src="recursos/dicas/texto.gif" width="288" alt="Criar uma caixa de texto e começar a escrever"> | <img src="recursos/dicas/nota.gif" width="288" alt="Escrever em um post-it e alternar para uma folha pautada"> |

| B · Caneta | Shift + B · Marca-texto |
| :---: | :---: |
| <img src="recursos/dicas/caneta.gif" width="288" alt="Desenhar um traço à mão livre"> | <img src="recursos/dicas/marca_texto.gif" width="288" alt="Realçar uma linha de texto com transparência"> |

| E · Borracha | Lista de tarefas |
| :---: | :---: |
| <img src="recursos/dicas/borracha.gif" width="288" alt="Apagar dois rabiscos e preservar os outros traços"> | <img src="recursos/dicas/checklist.gif" width="288" alt="Criar uma lista com três tarefas e marcar Escolher tema como concluída"> |

| Inserir link · Enter para confirmar |
| :---: |
| <img src="recursos/dicas/link.gif" width="288" alt="Clicar em Link, digitar o endereço e pressionar Enter para aplicá-lo ao texto selecionado"> |

</details>

<a id="atalhos"></a>
<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/marca_texto_branco.png"><img src="recursos/icones/marca_texto.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Atalhos</strong></summary>

| Ação | Atalho |
| --- | --- |
| Selecionar ou usar a mão | <kbd>V</kbd> ou <kbd>H</kbd> |
| Mover a câmera | Arraste com o botão direito, o do meio ou <kbd>Espaço</kbd>. Sem seleção, as setas navegam e **Shift** acelera. |
| Encaixar na grade | Selecione um ou mais elementos e pressione as setas. |
| Aproximar ou afastar | Roda do mouse sobre o ponto de interesse, de 1% a 400% |
| Centralizar sem ampliar | <kbd>Ctrl</kbd> + <kbd>0</kbd> |
| Voltar a 100% | <kbd>Ctrl</kbd> + <kbd>1</kbd> |
| Enquadrar seleção ou quadro inteiro | <kbd>Ctrl</kbd> + <kbd>2</kbd> ou <kbd>Ctrl</kbd> + <kbd>3</kbd> |
| Copiar, recortar, colar ou duplicar | **Ctrl + C / X / V / D** |
| Desfazer ou refazer | **Ctrl + Z** ou **Ctrl + Y** |
| Salvar agora ou renomear o quadro aberto | **Ctrl + S** ou **F2** |
| Ocultar as barras ou alternar tela cheia | **Tab** ou **F11** |

Na biblioteca, clique no isqueiro ao lado da marca para fechar o Nexo. O botão **···** ao lado de **+** permite mudar o lado do isqueiro.

**Enviar feedback** — No menu **···** da biblioteca ou do quadro, clique no inseto. Leia o aviso e confirme para abrir o GitHub. Descreva os passos, o resultado esperado e o observado. As issues são públicas. Remova informações pessoais antes de enviar. O Nexo não anexa dados automaticamente.

Os avisos aparecem no canto inferior direito. Se houver falha ao salvar, a mensagem continua visível enquanto o problema persistir.

</details>

## Configurações

**Dicas animadas** — Mantenha o ponteiro sobre uma ferramenta por meio segundo. A dica mostra o gesto, o atalho e uma explicação. O botão **···** mostra apenas a dica curta. Em **Comportamento**, desligue **Dicas animadas** para manter só as dicas simples ou desligue **Dicas dos controles** para ocultar ambas.

Na biblioteca, abra **···** ao lado de **+**. No quadro, use **···** na barra lateral. As três categorias começam abertas e o Nexo lembra quais você recolheu.

- **Aparência** reúne tema, granulação e zoom da interface.
- **Comportamento** permite escolher entre dicas simples, animadas ou desativadas. Na biblioteca, também permite inverter o lado do botão de fechar.
- **Integrações e arquivos** reúne o Discord e as opções para abrir arquivos `.nexo`.

Dentro de um quadro, o painel também oferece fundo, transparência e física do barbante. Se faltar espaço, role sobre o painel. **Exportar imagem** permanece no rodapé.

<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/preencher_branco.png"><img src="recursos/icones/preencher.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Aparência e comportamento</strong></summary>

| Opção | Ao abrir pela primeira vez |
| --- | --- |
| Tema e fundo | Escuro, fundo preto e grade desligada |
| Granulação, dicas dos controles e dicas animadas | Ativadas |
| Zoom da interface | 100% |
| Transparência ao passar o mouse | Ativada, intensidade de 75% |
| Física do barbante | Ativada |

Em **Aparência**, escolha entre fundo liso, pontilhado e grade. Os círculos de cor ajustam o fundo e as marcações. A cor do fundo aparece na miniatura e fica nas preferências locais de cada quadro.

O zoom da interface altera o tamanho dos controles sem mexer no quadro. No Windows, ajuste de 80% a 150%, conforme o espaço disponível, ou clique no percentual para voltar a 100%. No Linux, ajuste de 75% a 150%.

</details>

<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/transferir_branco.png"><img src="recursos/icones/transferir.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Discord e associação de arquivos</strong></summary>

Em **Integrações e arquivos**, ative **Discord Rich Presence** para mostrar a ferramenta em uso no Discord Desktop. **Mostrar nome no Discord** permite incluir o título do quadro. Ambas começam desligadas. A atividade não inclui o conteúdo nem o caminho dos arquivos.

**Associar arquivos .nexo** registra o executável para o seu usuário do Windows. Se outra instalação estiver registrada, confira o caminho e confirme a troca. A escolha de aplicativo padrão do Windows continua valendo. Abrir um quadro por duplo clique edita o arquivo no próprio local.

</details>

## Arquivos e backup

<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nuvem_branco.png"><img src="recursos/icones/nuvem.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Salvar, importar e atualizar com segurança</strong></summary>

| O que você quer levar? | Onde encontrar |
| --- | --- |
| Um quadro editável | Abra **···** no cartão da biblioteca e exporte o arquivo `.nexo`. |
| Todos os quadros | Clique na **nuvem** da biblioteca e exporte um ZIP. As preferências pessoais ficam de fora. |
| Quadros e preferências | Feche o Nexo e copie a pasta `quadros` inteira, incluindo `.preferencias.json`. |

A nuvem abre as **cópias locais**. Use as setas para percorrer as páginas de backups automáticos. Ao exportar, escolha um nome disponível. Para importar, escolha um ZIP ou um arquivo `.nexo`. Se houver nomes repetidos, passe o mouse sobre cada ícone para conferir o que a opção faz.

**Para transferir quadros**, exporte um backup na nuvem da biblioteca e importe o ZIP na outra instalação. No Windows, para levar também as preferências, feche o Nexo e copie a pasta `quadros` para uma instalação vazia. Confira os quadros na nova versão antes de remover a antiga.

Antes de atualizar o formato de um quadro antigo, o Nexo guarda uma cópia .bak.nexo ao lado dele. O formato 10 preserva fundos alternativos, vínculos e curvas. O formato 11 guarda cantos arredondados. O formato 12 preserva pinos desativados e conexões suspensas. O formato 13 guarda a moldura Polaroid e sua legenda. O formato 14 preserva os alinhamentos por parágrafo e as camadas.

> [!IMPORTANT]
> O **formato 15** passa a ser necessário ao salvar mais de um pino no mesmo elemento. Antes da migração, o Nexo preserva o quadro anterior em uma cópia `.bak.nexo`. A versão 1.9.0 não abre o formato 15. Para voltar a ela, abra a cópia anterior à migração.

</details>

<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/exportar_branco.png"><img src="recursos/icones/exportar.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Exportar uma imagem PNG</strong></summary>

No quadro, abra **··· → Exportar imagem** e escolha **Inteira**, **1/2**, **1/3** ou **1/4**. Confira as dimensões em pixels e a estimativa de tamanho antes de salvar.

A exportação enquadra o conteúdo do quadro inteiro, independentemente do zoom atual, sobre fundo preto e sem os controles do editor. **Inteira** usa o dobro da resolução do quadro a 100%. Para continuar editando em outro computador, leve também o arquivo `.nexo`.

</details>

## Versões

[Todos os releases](https://github.com/andrealvesjacintho/Nexo/releases) · Consulte as mudanças e os arquivos disponíveis em cada versão.

O Nexo usa **X.Y.Z**. Cada versão tem um único release.

- **X** indica a versão principal. A linha atual é 2.
- **Y** muda quando há uma funcionalidade importante ou um conjunto de melhorias com impacto perceptível.
- **Z** muda para correções de bugs e ajustes pontuais.

Versões experimentais recebem o sufixo `-alpha.1` ou `-beta.1` e são identificadas como pré-lançamento. A versão estável usa uma tag como `Nexo-2.1.0`.

## Sobre o projeto

<details>
<summary><strong>Estrutura e armazenamento local</strong></summary>

O Nexo usa Rust e mantém cada quadro em um arquivo SQLite `.nexo` com a mídia incorporada. Windows e Linux compartilham o modelo de dados e o histórico de edição em memória.

- **Windows** — Por padrão, os quadros, as preferências e as cópias automáticas ficam em `quadros`, ao lado de `Nexo.exe`. O instalador também registra a desinstalação e cria um atalho no menu Iniciar. A desinstalação preserva os quadros.
- **Cópias independentes** — Mantenha `pasta_quadros=quadros` no arquivo `nexo_config.ini`. Sem INI, o Nexo respeita um caminho legado explícito em `configuracao.json` e, na ausência dele, cria `quadros` na própria pasta. Duas cópias configuradas para um mesmo caminho compartilham os dados.
- **Linux** — O pacote Debian usa `$XDG_DATA_HOME/nexo/quadros` (normalmente `~/.local/share/nexo/quadros`). O Flatpak usa `~/.var/app/io.github.andrealvesjacintho.Nexo/data/nexo/quadros`. Cada instalação mantém seus quadros, preferências e recuperação juntos. Os dois pacotes usam o Nexo nativo.
- **Interface no Linux** — O GTK abre a edição de texto em uma janela própria. As categorias da ajuda ficam em uma lista. Fontes disponíveis e aparência dos controles variam com o sistema. Arquivos externos abertos no Linux passam pela importação. No Flatpak, use **Abrir com** no gerenciador de arquivos.
- `codigo/` contém o aplicativo Rust nativo e a integração com Win32 e Direct2D. `.cargo/` configura o runtime estático. `recursos/` contém os ícones, a logo e o pino embutidos.
- `linux/` contém a interface GTK 4 e a renderização em Cairo e Pango. `scripts/` reúne o empacotamento e o instalador.
- `builds/`, `logs/` e `codigo/target/` são locais. Guarde um backup dos quadros separadamente do repositório.

</details>

<details>
<summary><strong>Histórico de versões e escopo</strong></summary>

| Versão | Principais mudanças |
|---|---|
| 0.1 | Quadro infinito, imagens, pinos, linhas, histórico de edição e salvamento local. |
| 0.2 | Biblioteca, barbantes com física e conexões editáveis. |
| 0.3 | Texto rico, notas, backup, rotação, grupos e edição portátil. As formas geométricas e o estilo decorativo de post-it saíram do editor. |
| 0.4 | Ícones desenhados à mão, ferramentas de desenho, recorte e barras compactas. A opção livre do pino saiu do menu nessa série. |
| 0.5 | Exportação PNG, transformação de grupos e retorno da posição livre do pino. |
| 0.5.2 e ajustes posteriores | Discord opcional, zoom da interface, camadas com PgUp e PgDn, linhas e setas curvas presas às bordas, cantos arredondados, 32 ícones de quadro e transferência individual de quadros. |
| 0.5.2 · final | Configurações retráteis, temas claro e escuro, fundos por quadro e Polaroids com legendas adaptativas. |
| 1.0.0 | Primeira versão estável da série 1. Atalhos V e Ctrl + 2 revisados, suporte ao 2 numérico e indicação de links com Ctrl. |
| 1.0.1 | Seleção após colar imagens, reenvio da atividade no Discord e preservação do fundo ao importar. |
| 1.0.2 | Edição em grupos, ajustes de pinos e cordas e tempo contínuo no Discord. |
| 1.1.0 | Alinhamento por parágrafo, checklists, edição de palavras e prévia de textos. |
| 1.2.0 | Seleção múltipla e edição coletiva. |
| 1.3.0 | Navegação, encaixe e cinco camadas. |
| 1.4.0 | Conexões por clique e corte pela barra. |
| 1.5.0 | Imagens na área de transferência, Explorer e associação de arquivos. |
| 1.6.0 | Avisos unificados e configurações na biblioteca. |
| 1.7.0 | Feedback na biblioteca e nos quadros. |
| 1.8.0 | Dicas animadas das ferramentas. |
| 1.9.0 | Ajuda com 116 demonstrações, três pontos nas configurações, indicador de carregamento nos dois temas, instalador do Windows e versão nativa para Linux. |
| 2.0.0 | Vários pinos por elemento, cordas por área, seleção de curvas, configurações na biblioteca, margem de papel com recortes vetoriais e 23 demonstrações na ajuda. |
| 2.0.1 | Windows · Busca de fontes com campo e cursor, contraste no tema claro e remoção do aviso do F1. |
| 2.0.4 | **Adições** — Post-its retangulares por arraste, seleção de vários pinos do mesmo elemento e 18 novos ícones para capas. **Mudanças** — Novos pinos, cantos e fonte inicial dos post-its proporcionais ao elemento. Sem seleção de letras, a formatação vale para todo o texto. Feedback no rodapé, confirmações em cores neutras, papel sem sombra, contorno nas cores e separador mais suave no tema claro e avisos mais curtos. **Correções** — A prévia resume o conteúdo quando o maior lado ocupa até 88 px, independentemente da fonte. Shift preserva a proporção ao arrastar pelos cantos. A lateral da folha acompanha o redimensionamento. Destaque dos controles de zoom, transparência, reconexão e confirmação. Zoom e aviso de backup centralizados, conexões pelo pino mais próximo e prevenção de linhas e setas acidentais. |
| 2.1.0 · Overhaul | **Windows** — Cursor personalizado, animações opcionais, ajustes de contraste nos dois temas e edição parcial de cores HEX. Melhorias em links e correções nas listas e nas dicas. |
| 2.0.3 | Margens e separadores uniformes nas barras de pinos e cordas. A amostra de cor no painel do pino responde ao mouse nos dois temas. |
| 2.0.2 | Transição circular entre temas, checklist vetorial, ícones com contraste automático, edição HEX e seleção de cordas com Shift + clique. Arraste a ponta comum para reconectar as cordas selecionadas de uma vez. |

O Nexo é um quadro pessoal e local para Windows e Linux. Ficam fora do escopo login, sincronização em nuvem, vídeo, áudio, PDF incorporado, cartões de link, pesquisa, guias de alinhamento e caneta inteligente.

</details>

---

Desenvolvido com o Codex (OpenAI). Ideia, direção e ajustes por André.
