![Logo do Nexo](recursos/logo/nexo.png)

# Nexo

Quadro infinito pessoal para Windows x64, em português brasileiro. Organize imagens, textos e notas, prenda pinos e conecte pistas com linhas ou barbante. Os quadros são arquivos SQLite com mídia incorporada e salvamento automático local.

## <picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nexo_branco.png"><img src="recursos/icones/nexo.png" width="32" alt=""></picture> O que dá para fazer

| | Ferramenta | Como usar |
|---|---|---|
| <picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/selecionar_branco.png"><img src="recursos/icones/selecionar.png" width="32" alt=""></picture> | Quadro infinito | Cole imagens, recorte, agrupe, redimensione e gire os elementos. |
| <picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nota_branco.png"><img src="recursos/icones/nota.png" width="32" alt=""></picture> | Notas e texto | Use notas simples, folhas pautadas e texto com formatação por trecho. |
| <picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/corda_branco.png"><img src="recursos/icones/corda.png" width="32" alt=""></picture> | Nexos | Conecte pinos com barbantes ou linhas. Arraste o pino com **V** e segure **Shift** para encaixar em uma das nove posições. Clique no pino para editar cor e tamanho. |
| <picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nova_caneta_branco.png"><img src="recursos/icones/nova_caneta.png" width="32" alt=""></picture> | Desenho | Faça traços à mão livre, marque trechos e desenhe linhas e setas. |
| <picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nuvem_branco.png"><img src="recursos/icones/nuvem.png" width="32" alt=""></picture> | Cópias locais | A nuvem indica que o Nexo salvou uma cópia antes de atualizar um quadro antigo. Os arquivos permanecem no computador. |
| <picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/exportar_branco.png"><img src="recursos/icones/exportar.png" width="32" alt=""></picture> | Exportação | Salve a área ocupada do quadro em PNG, com quatro opções de resolução. |

## Aparência e configurações

No menu **···**, abra Aparência, Comportamento ou Integrações e arquivos. O Nexo lembra as categorias abertas. Em Aparência, escolha o tema e alterne entre fundo sem marcações, pontilhado e grade. A cor do fundo de cada quadro aparece na biblioteca e fica nas preferências locais, fora do arquivo .nexo.

## Atalhos e edição

- Arraste valores numéricos na horizontal para ajustar tamanhos. Ao redimensionar uma seleção, os pinos e as cordas internas acompanham a escala.
- Selecione uma imagem e use o botão de troca abaixo dela para alternar entre foto e Polaroid. Dê dois cliques na faixa inferior para editar a legenda. A legenda é preservada ao ocultar a moldura e os cantos arredondados voltam na foto normal.
- Após criar uma seta ou conectar pinos, a ferramenta volta à seleção. Para reposicionar o recorte de uma imagem, arraste o interior da área de recorte.

- Use **B** para a caneta, **Shift+B** para o marca-texto e **E** para a borracha. A borracha apaga o traço inteiro.
- Use o botão do meio ou Espaço e arraste para navegar. A roda controla o zoom do quadro. No menu lateral, ajuste a interface de 80% a 150%, conforme o espaço disponível. Clique no percentual para voltar a 100%.
- Use V para selecionar, H para navegar, T para texto, N para notas e P para pinos. Alterne entre nota e folha pautada mantendo a cor de cada estilo.
- Com L ou A, desenhe linhas ou setas. Cada ferramenta lembra sua cor. Shift trava o eixo. Arraste a alça central para curvar e as pontas para ligar às bordas. Arrastar pelo corpo solta os vínculos externos. Na amostra da barra, clique em cada ponta para adicionar ou remover a seta daquele lado. Clique no centro para alternar o tracejado.
- Com C, conecte pinos. Para ligar vários ao mesmo destino, selecione os elementos, pressione C e clique no pino de destino. Use as duas setas na barra da conexão para alternar entre linha e barbante.
- Arraste a bolinha no canto de uma foto selecionada individualmente para arredondá-la. Use PgUp e PgDn para mudar a ordem, Ctrl+G para agrupar e Ctrl+Shift+G para desagrupar.
- Segure **Alt** e arraste para duplicar a seleção. Acrescente **Shift** para restringir o movimento a um eixo. Ctrl+Z desfaz e Ctrl+Y refaz. F11 alterna a tela cheia. Na biblioteca, clique no isqueiro ao lado da marca para sair.

## Exportar uma imagem

No editor, abra **··· → Exportar imagem** na barra lateral. Escolha **Inteira**, **1/2**, **1/3** ou **1/4**, confira as dimensões em pixels e confirme o destino. O PNG inclui todo o conteúdo do quadro sobre fundo preto, mesmo o que estiver fora da tela. A qualidade inteira usa o dobro da resolução do quadro a 100% de zoom.

## Quadros e backups

No menu de cada quadro, escolha um dos 32 ícones, use uma capa ou exporte uma cópia individual com a mídia. Na biblioteca, clique na nuvem para exportar todos os quadros em ZIP ou importar um ZIP ou arquivo .nexo. As preferências pessoais ficam fora do backup. As setas abaixo das cópias automáticas permitem navegar quando houver mais de uma página. Se um nome já existir, passe o mouse sobre as opções para conferir cada ação. Ao exportar, escolha um nome disponível.

Antes de atualizar o formato de um quadro antigo, o Nexo guarda uma cópia .bak.nexo ao lado dele. O formato 10 preserva fundos alternativos, vínculos e curvas. O formato 11 guarda cantos arredondados. O formato 12 preserva pinos desativados e conexões suspensas. O formato 13 guarda a moldura Polaroid e sua legenda. Para voltar a uma edição que não reconhece o formato mais recente, use a cópia anterior à migração.

## Usar sem instalar

1. Baixe o ZIP do repositório pelo botão **Code → Download ZIP**. O executável está na raiz.
2. Extraia a pasta inteira em um local gravável e abra **Nexo.exe**. Mantenha **nexo_config.ini** junto dele.
3. Para transferir tudo, feche o aplicativo e copie a pasta **quadros** inteira, inclusive preferências. Para atualizar, extraia a nova versão em outra pasta e restaure a cópia ali.

## Compilar em um PC novo

Use Windows x64, PowerShell 7, Git, Visual Studio Build Tools com Desenvolvimento para desktop com C++ (MSVC x64 e Windows SDK), rustup e Rust 1.99.1 MSVC. Com esses programas instalados, execute no PowerShell. A primeira compilação precisa de acesso às dependências.

```powershell
git clone https://github.com/andrealvesjacintho/Nexo.git
Set-Location Nexo
rustup toolchain install 1.99.1-x86_64-pc-windows-msvc --profile minimal
./scripts/preparar_ambiente.ps1
./scripts/compilar.ps1
./scripts/empacotar_portatil.ps1
```

O primeiro script só verifica o ambiente. O segundo gera `codigo/target/release/nexo.exe`. O terceiro monta o ZIP em `builds/` sem dados pessoais. Para gerar a edição local, execute `./scripts/empacotar.ps1`.

## Dados e estrutura

- Com INI, `pasta_quadros=quadros` é relativa à pasta do executável. Ali ficam os arquivos .nexo, as cópias automáticas e .preferencias.json. Caminhos absolutos também são aceitos.
- Nos três pontos da lateral, **Associar arquivos .nexo** registra o caminho atual somente para seu usuário. Ao mover, refaça a associação. Desligue o mesmo controle para remover a associação. Abrir um arquivo edita o original no local.
- Sem INI, vale configuracao.json junto ao executável ou a biblioteca padrão em Documentos/Nexo/boards. A configuração antiga pode usar Documentos/Nexo/app/preferencias.json. Atualizar o executável não move quadros.
- `codigo/` contém o aplicativo Rust nativo e a integração com Win32 e Direct2D. `.cargo/` configura o runtime estático. `recursos/` contém os ícones, a logo e o pino embutidos.
- `scripts/` contém os comandos de compilação e distribuição.
- `builds/`, `logs/` e `codigo/target/` são locais. Guarde um backup dos quadros separadamente do repositório.

## Histórico resumido

| Versão | Principais mudanças |
|---|---|
| 0.1 | Quadro infinito, imagens, pinos, linhas, histórico de edição e salvamento local. |
| 0.2 | Biblioteca, barbantes com física e conexões editáveis. |
| 0.3 | Texto rico, notas, backup, rotação, grupos e edição portátil. As formas geométricas e o estilo decorativo de post-it saíram do editor. |
| 0.4 | Ícones desenhados à mão, ferramentas de desenho, recorte e barras compactas. A opção livre do pino saiu do menu nessa série. |
| 0.5 | Exportação PNG, transformação de grupos e retorno da posição livre do pino. |
| 0.5.2 e ajustes posteriores | Discord opcional, zoom da interface, camadas com PgUp e PgDn, linhas e setas curvas presas às bordas, cantos arredondados, 32 ícones de quadro e importação e exportação individual. |

## Escopo

O Nexo é um quadro pessoal e local para Windows. Ficam fora do escopo login, sincronização em nuvem, vídeo, áudio, PDF incorporado, cartões de link, pesquisa, guias de alinhamento, caneta inteligente e instalador.

## Discord Rich Presence

No menu lateral **···**, ative **Discord Rich Presence** para exibir a ferramenta atual no Discord Desktop. **Mostrar nome no Discord** inclui o título do quadro. As duas opções começam desligadas. Sem tempo de uso, botões, conteúdo ou caminhos de arquivos. A biblioteca aparece sem título de quadro.

## Créditos

Desenvolvido com o Codex (OpenAI). Ideia, direção e ajustes por André.
