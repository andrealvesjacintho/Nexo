![Logo do Nexo](recursos/logo/nexo.png)

# Nexo

Quadro infinito pessoal para Windows x64, em português brasileiro. Organize imagens, textos e notas, prenda pinos e conecte pistas com linhas ou barbante. Os quadros são arquivos SQLite com mídia incorporada e salvamento automático local.

## <picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nexo_branco.png"><img src="recursos/icones/nexo.png" width="32" alt=""></picture> O que dá para fazer

| | Ferramenta | Como usar |
|---|---|---|
| <picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/selecionar_branco.png"><img src="recursos/icones/selecionar.png" width="32" alt=""></picture> | Quadro infinito | Cole imagens, recorte, agrupe, redimensione e gire os elementos. |
| <picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nota_branco.png"><img src="recursos/icones/nota.png" width="32" alt=""></picture> | Notas e texto | Use notas simples, folhas pautadas e texto com formatação por trecho. |
| <picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/corda_branco.png"><img src="recursos/icones/corda.png" width="32" alt=""></picture> | Nexos | Conecte pinos com barbantes ou linhas. Para reposicionar um pino, escolha o último ícone do menu de posições e clique ou arraste no elemento. Volte à seleção com **V**. |
| <picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nova_caneta_branco.png"><img src="recursos/icones/nova_caneta.png" width="32" alt=""></picture> | Desenho | Faça traços à mão livre, marque trechos e desenhe linhas e setas. |
| <picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/nuvem_branco.png"><img src="recursos/icones/nuvem.png" width="32" alt=""></picture> | Cópias locais | A nuvem indica que o Nexo salvou uma cópia antes de atualizar um quadro antigo. Os arquivos permanecem no computador. |
| <picture><source media="(prefers-color-scheme: dark)" srcset="recursos/icones/exportar_branco.png"><img src="recursos/icones/exportar.png" width="32" alt=""></picture> | Exportação | Salve a área ocupada do quadro em PNG, com quatro opções de resolução. |

## Usar sem instalar

1. Baixe o ZIP do repositório pelo botão **Code → Download ZIP**. O executável está na raiz.
2. Extraia a pasta inteira em um local gravável e abra **Nexo.exe**. Mantenha **nexo_config.ini** junto dele.
3. Para transferir tudo, feche o aplicativo e copie a pasta **quadros** inteira, inclusive preferências. Para atualizar, extraia a nova versão em outra pasta e restaure a cópia ali.

## Compilar em um PC novo

Use Windows x64, PowerShell 7, Git, Visual Studio Build Tools com Desenvolvimento para desktop com C++ (MSVC x64 e Windows SDK), rustup e Rust 1.99.1 MSVC. Com esses programas instalados e autenticação no GitHub, execute no PowerShell. A primeira compilação precisa de acesso às dependências.

```powershell
git clone https://github.com/andrealvesjacintho/Nexo.git
Set-Location Nexo
rustup toolchain install 1.99.1-x86_64-pc-windows-msvc --profile minimal
./scripts/preparar_ambiente.ps1
./scripts/compilar.ps1
./scripts/empacotar_portatil.ps1
```

O primeiro script só verifica o ambiente. O segundo gera `codigo/target/release/nexo.exe`. O terceiro monta o ZIP em `builds/` sem dados pessoais. Para gerar a edição local, execute `./scripts/empacotar.ps1`. Para os testes regulares, use `cargo test --locked --manifest-path codigo/Cargo.toml`.

## Dados e estrutura

- Com INI, `pasta_quadros=quadros` é relativa à pasta do executável. Ali ficam os arquivos .nexo, as cópias automáticas e .preferencias.json. Caminhos absolutos também são aceitos.
- Nos três pontos da lateral, **Associar arquivos .nexo** registra o caminho atual somente para seu usuário. Ao mover, refaça a associação. **Remover associação** desativa o registro do Nexo. Abrir um arquivo edita o original no local.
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
| 0.5 | Exportação PNG, transformação de grupos e retorno da posição livre do pino. Rich Presence opcional com ícones brancos. |

## Escopo

O Nexo é um quadro pessoal e local para Windows. Ficam fora do escopo login, sincronização em nuvem, vídeo, áudio, PDF incorporado, cartões de link, pesquisa, guias de alinhamento, caneta inteligente e instalador.

## Discord Rich Presence

No menu lateral **···**, ative **Discord Rich Presence** para exibir a ferramenta atual no Discord Desktop. **Mostrar nome no Discord** inclui o título do quadro. As duas opções começam desligadas. Sem tempo de uso, botões, conteúdo ou caminhos de arquivos. A biblioteca aparece sem título de quadro.

## Créditos

Desenvolvido com o Codex (OpenAI). Ideia, direção e ajustes por André.
