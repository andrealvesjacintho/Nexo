<div align="center">
  <img src="recursos/logo/nexo.png" width="112" alt="Logo do Nexo">
  <h1>Nexo</h1>
  <p>Um quadro infinito para organizar pistas, conectar ideias e montar histórias.</p>
  <p><strong>Windows x64</strong> &nbsp;·&nbsp; Português brasileiro &nbsp;·&nbsp; Portátil &nbsp;·&nbsp; Salvamento local</p>
  <p><a href="https://github.com/andrealvesjacintho/Nexo/releases/latest"><strong>Baixar Nexo (.zip)</strong></a> &nbsp; · &nbsp; <a href="#ferramentas">Ferramentas</a> &nbsp; · &nbsp; <a href="#atalhos">Atalhos</a> &nbsp; · &nbsp; <a href="#arquivos-e-backup">Backup</a></p>
</div>

## Primeiro quadro

**Ajuda interativa** — O botão **?** à esquerda do backup abre 116 exemplos animados. Escolha uma das oito abas e clique em um item. Use a roda para percorrer a lista, as setas para avançar ou voltar e **Esc** para fechar. O guia funciona offline, inclusive com as dicas automáticas desligadas.

1. **Extraia o ZIP inteiro** em uma pasta onde você possa salvar arquivos. Abra `Nexo.exe` e mantenha `nexo_config.ini` ao lado dele.
2. Na biblioteca, clique em **+**. Arraste uma foto para o quadro ou cole com <kbd>Ctrl</kbd> + <kbd>V</kbd>. Pressione <kbd>N</kbd> e clique ao lado para escrever uma nota.
3. Saia da edição com <kbd>Esc</kbd>. Pressione <kbd>C</kbd>, clique na foto e depois na nota. Os pinos aparecem com a corda.

O Nexo salva as alterações automaticamente. Cada quadro é um arquivo `.nexo` com as imagens incorporadas. Você pode fechar o aplicativo e continuar de onde parou.

> [!TIP]
**Arrastar do Explorador** — Solte imagens no quadro ou na biblioteca para criar um quadro novo. Arraste arquivos `.nexo` ou backups `.zip` separadamente das imagens. Se houver nomes repetidos, decida quais cópias manter.

**Copiar uma foto** — Selecione uma imagem e use **Ctrl + C**. Outros aplicativos recebem a foto com o recorte. Ao colar no Nexo, as propriedades continuam editáveis.

> Perdeu o conteúdo de vista? **Ctrl + 3** enquadra o quadro inteiro. Para focar em uma pista, selecione-a e use **Ctrl + 2**.

## Ferramentas

Abra uma seção para ver os gestos, atalhos e detalhes de cada ferramenta.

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

</details>

<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nota_branco.png"><img src="recursos/icones/nota.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Fotos, Polaroids e legendas</strong></summary>

- **Recortar** — Dê dois cliques na foto. Arraste as alças para ajustar os limites ou o interior do recorte para reposicioná-lo. Clique fora para confirmar.
- **Arredondar** — Selecione uma foto individualmente e arraste a bolinha do canto.
- **Criar uma Polaroid** — Clique nas duas setas abaixo da foto. A moldura ganha uma textura fina, um contorno discreto e uma faixa maior embaixo. Use o círculo de cor para personalizá-la.
- **Escrever uma legenda** — Dê dois cliques na faixa inferior. O texto começa em Segoe Print e se ajusta ao espaço disponível. Você pode formatar trechos como em um bloco de texto.

A foto mantém a proporção original. Ao voltar à visualização normal, os cantos arredondados reaparecem. A legenda fica guardada para a próxima vez que você ativar a moldura.

</details>

<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nexo_branco.png"><img src="recursos/icones/nexo.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Pinos e posições</strong></summary>

Pressione **P** para colocar um pino. Com **V**, clique no próprio pino para editar cor e tamanho ou arraste-o livremente. Segure **Shift** durante o arraste para encaixá-lo em uma das nove posições.

Cada elemento aceita um pino e cada pino pode receber várias cordas. As conexões acompanham o pino quando ele muda de posição.

**Dica** — Arraste o número do tamanho para a esquerda ou direita. Esse gesto também funciona em outros campos numéricos, como o tamanho da fonte.

</details>

<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/corda_branco.png"><img src="recursos/icones/corda.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Barbantes, linhas e setas</strong></summary>

| Ferramenta | Como usar |
| --- | --- |
| **C** · Corda | Clique na origem e no destino ou arraste entre os pinos. Se faltarem pinos, o Nexo os cria ao concluir. **Esc** cancela. Use as duas setas na barra da conexão para alternar entre barbante com física e linha simples. |
| **L** · Linha | Arraste entre dois pontos. Segure **Shift** para travar na horizontal ou vertical. |
| **A** · Seta | Arraste as extremidades até as bordas dos elementos para prendê-las. Arraste a alça central para curvar. |

**Várias cordas de uma vez** — Selecione os elementos com pinos, pressione **C** e clique no pino de destino. Para cortar uma conexão, selecione a corda e clique na tesoura ou pressione **Delete**.

**Linhas e setas** — Clique no centro da amostra da barra para alternar entre traço contínuo e tracejado. Clique em cada ponta para adicionar ou tirar a flecha daquele lado. Arrastar pelo corpo solta as pontas das bordas. Cada ferramenta lembra a última cor usada.

Depois de criar uma seta ou conectar pinos, o Nexo volta à seleção. A ferramenta de linha continua ativa para desenhar em sequência.

</details>

<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nova_caneta_branco.png"><img src="recursos/icones/nova_caneta.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Texto, notas e desenho</strong></summary>

| Tecla | Ferramenta | Dica |
| --- | --- | --- |
| **T** | Texto | Clique para começar a digitar ou arraste para definir a largura. Selecione um trecho para alterar fonte, cor e estilo. |
| **N** | Nota | A fonte inicial é Segoe Print quando disponível. Use o botão de troca para alternar entre nota e folha pautada. Cada estilo guarda sua cor. |
| **B** | Caneta | Desenhe à mão livre e ajuste a espessura na barra. |
| **Shift + B** | Marca-texto | Destaque um trecho sem esconder o que está por baixo. |
| **E** | Borracha | Toque em um traço para apagá-lo por inteiro. |

Selecione uma ou mais linhas e use o botão de alinhamento. **Enter** inicia um parágrafo. Use **☑** para criar uma lista de tarefas, marque a caixa com um clique e pressione Enter em um item vazio para encerrar a lista.

Use **Ctrl + Backspace** para apagar uma palavra e **Ctrl + Shift + ← / →** para selecionar por palavra. A borda esmaecida indica mais conteúdo. Afaste o zoom para ver uma representação leve das linhas.

Durante a edição, **Ctrl + Z** desfaz a digitação. Depois de sair com **Esc**, a edição inteira conta como uma ação do quadro. Segure **Ctrl** sobre um link para ver o cursor em forma de mão. Clique para abrir.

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

Na biblioteca, clique no isqueiro ao lado da marca para fechar o Nexo. A engrenagem à direita de **+** permite mudar o lado do isqueiro em **Fechar à direita**.

**Enviar feedback** — Na engrenagem da biblioteca ou no menu **···** do quadro, clique no inseto. Leia o aviso e selecione **Abrir GitHub**. Descreva os passos, o resultado esperado e o observado. As issues são públicas. Remova informações pessoais antes de enviar. O Nexo não anexa dados automaticamente.

Os avisos aparecem no canto inferior direito. Se houver falha ao salvar, a mensagem continua visível enquanto o problema persistir.

</details>

## Configurações

**Dicas animadas** — Mantenha o ponteiro sobre uma ferramenta por meio segundo. A dica mostra o gesto, o atalho e uma explicação. Em **Comportamento**, desligue **Dicas animadas** para manter só as dicas simples ou desligue **Dicas dos controles** para ocultar ambas.

Abra **···** na barra lateral. As categorias começam recolhidas e o Nexo lembra quais ficaram abertas. Se faltar espaço, use a roda do mouse sobre o painel. **Exportar imagem** permanece no rodapé.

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

O zoom da interface altera o tamanho dos controles. Ajuste de 80% a 150%, conforme o espaço disponível, ou clique no percentual para voltar a 100%.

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

**Para atualizar**, extraia a nova versão em outra pasta. Com o Nexo fechado, copie a pasta `quadros` para a nova instalação. Confira os quadros antes de remover a pasta antiga.

Antes de atualizar o formato de um quadro antigo, o Nexo guarda uma cópia .bak.nexo ao lado dele. O formato 10 preserva fundos alternativos, vínculos e curvas. O formato 11 guarda cantos arredondados. O formato 12 preserva pinos desativados e conexões suspensas. O formato 13 guarda a moldura Polaroid e sua legenda. Para voltar a uma edição que não reconhece o formato mais recente, use a cópia anterior à migração.

</details>

<details>
<summary><picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/exportar_branco.png"><img src="recursos/icones/exportar.png" width="26" align="absmiddle" alt=""></picture> &nbsp;<strong>Exportar uma imagem PNG</strong></summary>

Abra **··· → Exportar imagem** e escolha **Inteira**, **1/2**, **1/3** ou **1/4**. Confira as dimensões em pixels e a estimativa de tamanho antes de salvar.

A exportação enquadra o conteúdo do quadro inteiro, independentemente do zoom atual, sobre fundo preto e sem os controles do editor. **Inteira** usa o dobro da resolução do quadro a 100%. Para continuar editando em outro computador, leve também o arquivo `.nexo`.

</details>

## Versões

[Todos os releases](https://github.com/andrealvesjacintho/Nexo/releases) · Baixe o arquivo ZIP da versão desejada.

O Nexo usa **X.Y.Z**. Cada versão tem um único release.

- **X** indica a versão principal. A linha atual é 1, sem planos para a versão 2.
- **Y** muda quando há uma funcionalidade importante ou um conjunto de melhorias com impacto perceptível.
- **Z** muda para correções de bugs e ajustes pontuais.

Versões experimentais recebem o sufixo `-alpha.1` ou `-beta.1` e são identificadas como pré-lançamento. A versão estável usa uma tag como `Nexo-1.0.0`.

## Sobre o projeto

<details>
<summary><strong>Estrutura e armazenamento local</strong></summary>

O Nexo usa Rust, Win32, Direct2D e DirectWrite. Cada arquivo `.nexo` é um banco SQLite com a mídia incorporada.

- Com INI, `pasta_quadros=quadros` é relativa à pasta do executável. Ali ficam os arquivos .nexo, as cópias automáticas e .preferencias.json. Caminhos absolutos também são aceitos.
- Sem INI, vale configuracao.json junto ao executável ou a biblioteca padrão em Documentos/Nexo/boards. A configuração antiga pode usar Documentos/Nexo/app/preferencias.json. Atualizar o executável não move quadros.
- `codigo/` contém o aplicativo Rust nativo e a integração com Win32 e Direct2D. `.cargo/` configura o runtime estático. `recursos/` contém os ícones, a logo e o pino embutidos.
- `scripts/` contém os comandos de compilação e distribuição.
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
| 1.9.0 | Ajuda interativa e distribuição. |
| 1.8.0 | Dicas animadas das ferramentas. |
| 1.7.0 | Feedback na biblioteca e nos quadros. |
| 1.6.0 | Avisos unificados e configurações na biblioteca. |
| 1.5.0 | Imagens na área de transferência, Explorer e associação de arquivos. |
| 1.4.0 | Conexões por clique e corte pela barra. |
| 1.3.0 | Navegação, encaixe e cinco camadas. |
| 1.2.0 | Seleção múltipla e edição coletiva. |
| 1.1.0 | Alinhamento por parágrafo, checklists, edição de palavras e prévia de textos. |
| 1.0.2 | Edição em grupos, ajustes de pinos e cordas e tempo contínuo no Discord. |
| 1.0.1 | Seleção após colar imagens, reenvio da atividade no Discord e preservação do fundo ao importar. |

O Nexo é um quadro pessoal e local para Windows. Ficam fora do escopo login, sincronização em nuvem, vídeo, áudio, PDF incorporado, cartões de link, pesquisa, guias de alinhamento, caneta inteligente e instalador.

</details>

---

Desenvolvido com o Codex (OpenAI). Ideia, direção e ajustes por André.
