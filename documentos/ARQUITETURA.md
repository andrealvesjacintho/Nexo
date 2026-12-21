> Registro histórico até a prévia 0.3.0. Para caminhos e comandos atuais, consulte ../GUIA_GERAL.txt. Não execute os ensaios antigos de área de transferência.

# Nexo — decisões de implementação até o MVP 2

## Formato do quadro

Escolha: SQLite com extensão .nexo. A implementação usa SQLite incorporado
via rusqlite, transações WAL com synchronous=FULL e mídia em blocos de 1 MiB.
O WAL é o diário temporário de recuperação e é consolidado mediante checkpoint.
No fechamento normal, o modo volta para DELETE e o banco permanece sozinho.
A gravação transacional substitui a troca do arquivo completo a cada edição.
A camada de persistência é independente do núcleo e da interface.

### Experimento local

Executado em Windows x64 com `cargo run --offline --bin storage_bench` (debug).
Carga sintética idêntica de 64 MiB em 64 blocos, 30 alterações pequenas e duráveis.
ZIP sem recomprimir mídia, ZIP64 habilitado, diário externo com sync_all,
consolidação em arquivo temporário e substituição. SQLite WAL FULL com inserção
e checkpoint inicial, atualização do estado e checkpoint final TRUNCATE/DELETE.

| Medida | ZIP64 + diário | SQLite WAL |
|---|---:|---:|
| Criação | 236,98 ms | 690,02 ms |
| Edição mediana | 4,24 ms | 2,07 ms |
| Fechamento | 383,40 ms | 12,98 ms |
| Tamanho final | 67.115.033 bytes | 67.211.264 bytes |

SQLite inicializou mais lentamente, mas ofereceu aproximadamente 2x menor
latência mediana de edição e 29,5x menor tempo de consolidação nesta amostra.
A vantagem principal é que a mídia existente não precisa ser reescrita na
consolidação de alterações de metadados. O teste checou a revisão após reabrir
ambas as alternativas e executou quick_check no SQLite. São números de uma
execução de um teste pequeno, não um benchmark de quadros de vários gigabytes.

## Revisão incremental e formato 2

O motor continua em Rust, Win32, DirectWrite e Direct2D sobre D3D11/DXGI. O histórico usa estados lógicos com mídia referenciada por identificador. Um arraste acumula a prévia durante o gesto e registra uma única edição ao soltar. Cancelar restaura o estado inicial. A câmera fica fora do histórico e usa f64 até a projeção na tela.

O deslocamento de pixels na colagem vinha de cabeçalhos DIB V5 com máscaras RGB repetidas. O leitor confere máscaras e comprimento esperado antes de corrigir o início do bitmap, inclusive em mídias antigas. Os bytes originais permanecem no banco. Imagens entram com até 640 unidades no maior lado. A visualização decodificada usa até 8192 pixels de lado. Os arquivos originais continuam incorporados.

- `model.rs` e `camera.rs` mantêm os dados e a matemática. `app.rs` coordena os gestos e as transações de edição. `window.rs` recebe as mensagens Win32.
- `render.rs` descarta imagens e conexões fora da câmera. `ui.rs` mantém os controles. `connections.rs` define trajetórias, seleção e estilos. A ordem de desenho coloca as cordas acima das imagens e os pinos acima das cordas. A interface flutuante é a última camada.
- `library.rs` controla os cartões, o carregamento e a troca de quadro. Abertura, leitura das mídias, geração das prévias, decodificação WIC e fechamento usam tarefas em segundo plano. O envio dos bitmaps à GPU ainda ocorre na thread gráfica. Muitas imagens grandes podem exigir bastante memória. As miniaturas usam as cores e curvas em repouso ou uma capa gravada no próprio quadro.
- `storage.rs` isola a persistência. Há uma reserva exclusiva por sessão. A fila grava cada edição em transação e tenta novamente se a gravação falhar. A consolidação ocorre após 600 ms de inatividade, em Ctrl+S e ao sair do quadro. Ao renomear, a sessão preserva a mídia usada apenas no histórico. O teste de recuperação interrompe um subprocesso após a transação WAL, antes de fechar o banco. Uma edição que ainda esteja apenas na fila em memória pode se perder numa queda.
- O leitor aceita a versão 1. Ao gravar, o banco passa a `user_version=2`, com padrões de compatibilidade para cor, posição, curvatura e tipo. O ID de mídia zero representa o pino avulso. O modelo conserva pressão por amostra para uso futuro. Uma imagem tem até um pino, com várias conexões distintas. A borda automática considera o primeiro vizinho conectado. O controle central define o desvio do ponto médio de uma parábola.
- As preferências são pessoais e ficam fora dos quadros. O primeiro uso mantém a linha simples do MVP 1. O último tipo escolhido passa a valer para as próximas conexões. Grade começa desligada. Granulação e física começam ligadas. Um quadro aberto por argumento usa a pasta do arquivo como biblioteca para permitir testes isolados.

## Barbante e medições originais da versão 0.2.0

A textura é original e procedural em `fibers.rs`. Cada cor gera um padrão transparente de 512 × 48 pixels em BGRA pré-multiplicado. O pincel repete o padrão preservando a fase de um segmento para o próximo. O único PNG de pino é o fornecido pelo usuário. Em espessuras inferiores a 1,6 pixel usa-se um traçado simplificado.

`rope.rs` usa Verlet a 60 Hz, amortecimento, cinco passagens de restrições de distância e de 4 a 44 segmentos conforme o comprimento projetado. A curva de repouso tem flecha de 14% do comprimento, limitada a 164 unidades. Com a física desligada a curva fica estática e texturizada. O barbante não tem edição manual de curvatura. Ao estabilizar, a física dorme. A janela parada só redesenha quando há alteração ou solicitação de pintura.

Resultados locais em release, em milissegundos. O primeiro ensaio mede somente atualização das âncoras e simulação, com 30 passos de aquecimento e 300 amostras. Todas as cordas estavam adormecidas após 240 passos sem movimento.

| Cordas | Segmentos | Mediana | P95 |
| ---: | ---: | ---: | ---: |
| 100 | 18 | 0,173 | 0,207 |
| 500 | 18 | 0,867 | 0,946 |
| 1.000 | 18 | 1,748 | 1,821 |
| 1.000 | 4 | 0,441 | 0,451 |

O segundo ensaio usa janela visível, superfície de 1184 × 761, zoom de 100%, duas âncoras por conexão, 380 unidades de vão horizontal e espessura 6. Move uma ponta por conexão, sincroniza as âncoras, executa um passo e desenha a janela até Present(1). São 10 quadros de aquecimento e 60 amostras em sequência. A sincronização da tela participa do resultado. O teste mede o tempo do laço de desenho, sem simular a fila de eventos de uma sessão inteira.

| Cena | Mediana | P95 |
| --- | ---: | ---: |
| 1.000 linhas simples | 5,559 | 5,651 |
| 100 barbantes | 5,550 | 5,645 |
| 500 barbantes | 9,351 | 9,677 |
| 1.000 barbantes | 16,391 | 17,006 |

Nas três execuções locais com 1.000 barbantes a mediana variou de 16,39 a 17,06 ms. Isso pode ultrapassar os 16,67 ms por quadro necessários para 60 FPS. A carga de imagens, a GPU e a frequência do monitor podem alterar os tempos. Os comandos de reprodução estão em `README.md`.

## Refinamento 0.2.1

Na versão original, o movimento do mouse invalidava a janela continuamente. O Windows podia atender sucessivas pinturas antes de entregar WM_TIMER. A apresentação mantinha a cadência e a simulação ficava sem avançar. No teste com 100 cordas, a âncora se moveu em 714 de 719 intervalos e o ponto intermediário da primeira corda permaneceu parado em todos.

A nova fila processa os eventos de entrada antes de apresentar o quadro. Usa DXGI flip sequential, Present(1), limite de um quadro e o sinal de disponibilidade da swap chain. Quando o sinal está indisponível, usa o limite do dispositivo. Durante a captura, o programa consulta a posição atual do cursor e combina movimentos que chegaram juntos. A janela volta a aguardar mensagens quando o fio está estabilizado e não há animação ou tarefa pendente.

A integração de Verlet avança a 120 Hz, com seis passagens de restrições por passo, até seis passos acumulados por quadro e interpolação dos pontos internos. Os dois estados acompanham parte do deslocamento das extremidades para reduzir a dobra junto aos pinos. Uma correção de curvatura atenua vincos. A malha tem de 4 a 64 segmentos. O desenho da textura pode juntar segmentos com desvio de até 0,45 unidade de tela. A granulação é um pincel reutilizável. O caminho projetado usa memória local de tamanho fixo e o mapa de âncoras é reutilizado.

Em `hover.rs`, RADIUS_PX e MIN_ALPHA controlam o gradiente radial de 60 pixels físicos e a opacidade central de 25%. A animação dura cerca de 85 ms na entrada e 140 ms na saída. A máscara de opacidade atua só no desenho. O teste de seleção usa o traçado integral.

Em `model.rs`, Pin::TIP e Pin::NECK são os pontos de referência em pixels do PNG original. A agulha metálica é desenhada sob o pino porque essa região do arquivo é sombreada. A posição gravada representa a ponta. Os extremos da conexão são calculados no pescoço. O tamanho manual é preservado e o formato do quadro não mudou.

Os ícones usam caminhos vetoriais em uma caixa de 24 × 24 unidades lógicas, escala uniforme e alinhamento de traços à grade física. A janela trata WM_DPICHANGED. Testes nas telas de 96 e 120 DPI e, em modo de depuração, com NEXO_TEST_DPI=144. O executável instalado ignora essa variável.

### Arraste medido

Ensaio com o mesmo movimento sintético de uma imagem na fila Win32 da janela de teste, 4,5 segundos por cenário, excluindo os primeiros 500 ms. Compilação release, RTX 3060, tela principal de aproximadamente 180 Hz, resolução 1920 × 1080. Os tempos em ms são intervalos entre retornos consecutivos de Present. O teste não mede a latência física do mouse até a tela.

| Versão | Barbantes | Intervalos | Mediana | p95 | p99 | Ponto intermediário repetido |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 0.2.0 | 1 | 720 | 5,557 | 5,670 | 5,719 | 100% |
| 0.2.1 | 1 | 720 | 5,551 | 5,743 | 5,865 | 0% |
| 0.2.0 | 10 | 720 | 5,557 | 5,661 | 5,705 | 100% |
| 0.2.1 | 10 | 719 | 5,552 | 5,750 | 5,889 | 0% |
| 0.2.0 | 100 | 719 | 5,553 | 5,680 | 6,802 | 100% |
| 0.2.1 | 100 | 715 | 5,570 | 6,011 | 6,230 | 0% |

A mediana permaneceu próxima de um ciclo do monitor. O p95 aumentou um pouco. Na versão final, 3 dos 715 intervalos com 100 cordas excederam 8,33 ms. Em repouso no mesmo quadro de demonstração, o processo usou 15,625 ms de CPU em 15,80 s na 0.2.0 e 31,25 ms em 15,56 s na 0.2.1. Isso equivale a 0,008% e 0,017% da capacidade dos 12 processadores lógicos. A granularidade do contador é relevante nesses valores baixos. As oito amostras inteiras de GPU indicaram 0% nas duas versões. A memória privada foi de 71,5 e 71,6 MiB, respectivamente.

Para repetir em uma janela isolada, com a tela principal a 100% e sem usar o mouse durante a execução, rode na raiz do projeto

```powershell
foreach ($n in 1,10,100) {
    $env:NEXO_DRAG_COUNT = "$n"
    cargo test --offline --release --bin nexo drag_frame_times -- --ignored --nocapture
}
```

Os registros ficam em `target/arraste-1.csv`, `target/arraste-10.csv` e `target/arraste-100.csv`.

## Decisões para fases posteriores

- Backup manual consolida e inclui todos os quadros, sem configurações pessoais.
- Exportação acima do limite técnico oferece divisão em imagens, redução confirmada ou troca de formato. Nunca reduz silenciosamente.
- A medição com formas entra no Bloco 5.

## MVP 3A · Blocos 2 e 3

O seletor de cores usa HSV e opacidade independente. A edição fica pendente até Aplicar ou Enter. As oito últimas combinações RGBA entram nas preferências pessoais. A escolha aplicada pertence ao quadro. Nos pinos e nas cordas, a opacidade de interação multiplica a opacidade escolhida.

### Leitura e gravação

- O leitor aceita SQLite com `user_version` de 1 a 3. O primeiro salvamento que inclui texto eleva o formato a 3 na mesma transação que grava o documento. Arquivos sem texto continuam em 2 se nunca chegaram a 3. Um arquivo 3 nunca é rebaixado, inclusive ao desfazer a criação da última caixa.
- O campo opcional `text` contém a string UTF-8, os trechos medidos em unidades UTF-16, o alinhamento e o fundo da caixa. Um elemento com mídia zero e sem texto é um pino livre. As referências a família e variante (normal, negrito, itálico ou ambas) ficam em cada trecho. A validação rejeita intervalos de tamanho inconsistente e cortes no meio de pares substitutos.
- O modelo compartilha cada caixa imutável por Arc entre instantâneos. O editor ativo usa a representação por unidade UTF-16 do protótipo, com compactação de trechos contíguos iguais ao gravar. A caixa e as conexões passam pelo histórico, cópia, seleção e persistência usados para imagens.
- Para uma seleção com texto, o cabeçalho binário interno da seleção passa para 2. As seleções antigas continuam legíveis. Trechos selecionados no editor são oferecidos ao Windows em CF_UNICODETEXT e Nexo.RichText.v1. Links externos são texto e apenas HTTP(S) é aberto com Ctrl+clique.
- O layout do DirectWrite é reaproveitado enquanto o conteúdo e a largura não mudam. Mover e ampliar transformam o desenho. O cursor é estático. A busca de fontes consulta o catálogo local e preserva os nomes originais ao usar Arial. WM_FONTCHANGE e a retomada do foco com fontes pendentes renovam o catálogo e descartam os layouts antigos. O IME usa a composição nativa junto ao cursor e insere a string confirmada em uma edição.
- Para testar a migração, o teste de janela copiou `target/021/Detalhe.nexo` (3 elementos, 3 cordas) e `target/030/Cópia de grupo.nexo` (6 elementos, 6 cordas). Abriu as cópias, inseriu texto, fechou, conferiu versão 3 e integridade SQLite, reabriu e comparou os elementos e conexões. Os arquivos de amostra são locais em target. A suíte regular inclui outros testes autocontidos de legado, recuperação e texto.

### Medição de texto

Build release em GeForce RTX 3060, janela 1184 × 761, zoom de 10%, câmera em movimento. Cada caixa visível tem três linhas, dois trechos e fundo preenchido. O tempo cobre a chamada de quadro até o retorno da apresentação, com 10 quadros de aquecimento e 60 medidos. A medição não inclui a abertura do arquivo.

| Caixas | Mediana | P95 |
|---:|---:|---:|
| 100 | 5,557 ms | 5,691 ms |
| 500 | 5,549 ms | 5,667 ms |
| 1.000 | 8,601 ms | 9,279 ms |

Em dois segundos parado, o teste registrou zero solicitações de redesenho pelo estado interno. A espera de mensagens voltou ao modo sem temporizador. Para repetir, execute `cargo test --offline --release --bin nexo bench_texto -- --ignored --nocapture`.
