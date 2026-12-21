> Registro histórico até a prévia 0.3.0. Para caminhos e comandos atuais, consulte ../GUIA_GERAL.txt. Não execute os ensaios antigos de área de transferência.

# Nexo · MVP 3A · 0.3.0 · prévia do Bloco 3

Aplicativo local para Windows x64, em Rust com Win32, Direct2D, DirectWrite e D3D11/DXGI.

## Prévias para teste

Os executáveis `Nexo-0.3.0-Bloco2.exe` e `Nexo-0.3.0-Bloco3.exe` ficam em `Documentos\Nexo\app\v0.3.0`. O executável principal e a prévia do Bloco 1 continuam nas posições anteriores. Todos usam a mesma biblioteca.

**Para testar com um quadro existente, duplique-o pela biblioteca antes de inserir texto.** Assim que um quadro recebe texto, o salvamento automático marca o arquivo como formato 3. Ele passa a exigir o Bloco 3 ou uma versão compatível, mesmo se o texto for desfeito depois.

- Selecione a amostra de cor de um pino ou corda. Digite ou cole o HEX de seis dígitos, use o círculo e ajuste o brilho na vertical e a opacidade na horizontal. Aplicar ou Enter confirma a edição. Esc cancela. O painel guarda as oito combinações recentes nas preferências locais.
- Pressione T e clique no quadro. Para voltar à edição de uma caixa, dê dois cliques. Arraste para selecionar um trecho, use Shift com as setas ou Ctrl+A. A roda rola o texto em edição quando o ponteiro está dentro da caixa. Esc ou OK encerra a edição.
- Clique no nome da fonte e digite parte do nome para filtrar. Clique no número para definir o tamanho. Use Ctrl+B, Ctrl+I, Ctrl+U ou os botões da barra. A cor vale para a seleção ou para o que for digitado a seguir. Fundo e alinhamento valem para a caixa. Para tirar o fundo, aplique 0% de opacidade.
- Use os botões de lista para os parágrafos selecionados. Enter continua a lista. Enter em item vazio encerra a lista. Ctrl+K associa um endereço HTTP ou HTTPS à seleção. Apague o campo para remover o link. Ctrl+clique abre no navegador padrão.
- Ctrl+V no quadro cria uma caixa para texto ou URL. Durante a edição, recorte e cópia operam sobre o trecho selecionado. O Nexo preserva a formatação dos trechos copiados no aplicativo. Saia da edição para copiar o objeto completo, duplicar com Ctrl+D, mover ou redimensionar. O tamanho da fonte permanece constante ao arrastar as alças da caixa.

## Teste do Bloco 1

Abra `Documentos\Nexo\app\Nexo-0.3.0-Bloco1.exe`. A prévia usa a mesma biblioteca da versão 0.2.1. Os dois executáveis respeitam a reserva de um único editor por quadro.

- Com V, selecione uma imagem ou um grupo por área. Ctrl+C copia, Ctrl+X recorta e Ctrl+V cola. A área de transferência do Windows guarda a seleção do Nexo e os bytes das mídias. É possível encerrar o processo de origem e colar em outro quadro.
- O canto superior esquerdo do grupo colado fica sob o cursor. Fora da janela, a colagem usa 24 unidades de tela de deslocamento ou o centro da janela se a posição estiver fora da vista. Ctrl+D duplica com o mesmo deslocamento, mantendo a área de transferência.
- Alt + arraste duplica após três unidades de movimento. Alt + Shift limita o deslocamento ao eixo dominante. Soltar confirma. Esc cancela. Cada edição ocupa uma ação do histórico.
- Os novos itens ficam acima dos anteriores, mantendo a ordem relativa. As conexões internas acompanham o grupo. As que cruzam a seleção ficam de fora. O modo de borda automática continua calculando a posição pelo primeiro vizinho conectado.
- O formato da seleção preserva os metadados de opacidade e rotação. A alça de rotação pertence ao Bloco 5. A prévia do Bloco 3 acrescenta texto e endereços HTTP/HTTPS.

## Refinamentos da 0.2.1

- A corda se prende ao pescoço do pino. A ponta da agulha indica a posição salva no quadro. O tamanho escolhido para o pino continua valendo.
- Passe o mouse pelo traçado para enxergar o conteúdo abaixo dele. Só o trecho junto ao cursor fica translúcido. Durante a criação ou a religação, a corda aparece por inteiro.
- O arraste usa a posição mais recente do cursor e a física roda a 120 Hz, com interpolação. Os ícones e as áreas de clique acompanham o DPI de cada monitor.
- O título e o cabeçalho da biblioteca ficam só com texto até a chegada do logotipo.

## Experimente o quadro

1. Execute `Documentos\Nexo\app\Nexo.exe`. Em **Meus quadros**, clique em **Novo quadro**, digite um nome e pressione Enter. Use F2 ou dê dois cliques no nome para renomear o arquivo.
2. Cole imagens com Ctrl+V na posição do cursor ou solte arquivos de imagem do Explorador. Clique em **Nexo OFF** na barra da imagem para ativar o pino. A amostra colorida abre a paleta e a edição por HEX.
3. Use **P** para colocar um pino solto no fundo, fixar um Nexo numa imagem ou arrastar um pino pela imagem. As posições predefinidas estão nos três pontos da barra da imagem.
4. Use **C** e escolha **Barbante** ou **Linha simples**. Arraste de pino a pino. A escolha fica salva. O arraste direto de um pino fixado com a ferramenta Seleção também usa a última escolha.
5. Volte a **V** e clique na conexão. Arraste o ponto central da linha para curvá-la. Para religar, arraste a alça de uma das pontas até outro pino. Delete corta. Remover o Nexo de uma imagem corta as cordas ligadas a ele. Ctrl+Z restaura o conjunto.
6. Arraste no vazio para selecionar por área ou acrescente itens com Shift+clique. Arraste o grupo por um de seus itens. Use as alças dos cantos para redimensionar e segure Shift para alterar a proporção das imagens. Esc cancela e volta à Seleção.
7. Na barra lateral, abra **···** para alternar grade, granulação ou física. Mova uma imagem com barbante e observe a estabilização. Sem física, o barbante conserva o arco e a textura.
8. A seta superior volta à biblioteca após consolidar o quadro. No cartão, **···** oferece renomear, escolher emoji, usar uma imagem de capa, restaurar a miniatura, duplicar ou excluir com confirmação. A exclusão confirmada é permanente.

## Navegação e arquivos

- H, botão central ou Espaço + arraste movem a câmera. A roda aproxima e afasta pelo cursor de 1% a 400%. Ctrl+0 retorna à origem. Um clique na porcentagem volta a 100%.
- Ctrl+Z desfaz. Ctrl+Y ou Ctrl+Shift+Z refaz. O histórico de edição dura uma sessão do quadro.
- Ctrl+N cria, Ctrl+O abre e Ctrl+S solicita a consolidação. Cada edição concluída entra automaticamente na fila de gravação. Aguarde o fechamento normal antes de copiar um quadro.
- Os quadros ficam em `Documentos\Nexo\boards`. A prévia do Bloco 3 lê os formatos 1, 2 e 3. A preferência local fica em `Documentos\Nexo\app\preferencias.json`.
- O protótipo original permanece disponível como alvo separado. A prévia do Bloco 3 inclui o editor no quadro. Notas, formas, rotação, exportação e backup manual ainda estão pendentes.

## Verificação na raiz do projeto

```powershell
cargo test --offline --bin nexo
cargo build --offline --release --bin nexo
cargo build --offline --bin inspect_board
cargo run --offline --release --bin rope_bench
cargo test --offline --release --bin nexo window_tests -- --ignored --nocapture --test-threads=1
powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -File tests\smoke.ps1 -UseKeyboard
powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -File tests\drop_smoke.ps1
powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -File tests\text_smoke.ps1
```

Os testes com janela usam o desktop interativo. O teste de imagens usa o teclado, move o cursor e tenta restaurar a área de transferência. O teste de texto requer a área de transferência vazia e usa mensagens nativas. O teste de migração das prévias usa as amostras locais indicadas em ARQUITETURA.md. Os quadros sintéticos ficam em `target`. O teste de recuperação executa seu auxiliar de encerramento abrupto em um subprocesso. Consulte `ARQUITETURA.md` para os critérios e medições.
