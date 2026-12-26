// Um catálogo compartilhado mantém o atalho, a explicação e seu GIF sempre juntos.
// Um quadro do GIF original dura 40 ms. O reprodutor acelera apenas as demonstrações.
pub const PASSO_DEMO_MS: u64 = 25;

pub struct Exemplo {
    pub titulo: &'static str,
    pub tecla: &'static str,
    pub dica: &'static str,
    pub gif: &'static [u8],
}

pub const GRUPOS: &[(&str,usize,usize)] = &[
    ("Ferramentas",0,12),
    ("Biblioteca",12,14),
    ("Quadro",26,16),
    ("Imagens",42,9),
    ("Texto",51,17),
    ("Conexões",68,18),
    ("Ajustes",86,18),
    ("Backup",104,12),
];

// A descompressão acontece uma vez por troca de cena. Não há acesso a arquivos no uso.
impl Exemplo {
    pub fn dados(&self) -> Option<Vec<u8>> {
        miniz_oxide::inflate::decompress_to_vec_with_limit(self.gif, 4 * 1024 * 1024).ok()
    }
}
macro_rules! cena {
    ($arquivo:literal, $titulo:literal, $tecla:literal, $dica:literal) => {
        Exemplo {
            titulo: $titulo, tecla: $tecla, dica: $dica,
            gif: include_bytes!(concat!(env!("OUT_DIR"), "/dicas/", $arquivo, ".gif"))
        }
    };
}
pub static EXEMPLOS: &[Exemplo] = &[
    // Ferramentas
    cena!("selecionar", "Selecionar", "V", "Clique para selecionar e arraste para mover. A tecla Delete apaga a seleção."),
    cena!("mover", "Mover quadro", "H", "Arraste para navegar. Também vale o botão direito, o do meio ou Espaço e arraste."),
    cena!("pino", "Pino", "P", "Clique em outro ponto para adicionar mais um pino. Clique no pino para editar ou arraste para mover."),
    cena!("corda", "Corda", "C", "Clique na origem e depois no destino. Os pinos que faltam aparecem com a corda."),
    cena!("texto", "Texto", "T", "Clique para escrever. Arraste para definir a largura da caixa de texto."),
    cena!("nota", "Nota", "N", "Clique no quadro e escreva. Use o botão de troca para alternar entre nota e papel."),
    cena!("linha", "Linha", "L", "Arraste entre dois pontos. Segure Shift para traçar na horizontal ou na vertical."),
    cena!("seta", "Seta", "A", "Arraste na direção da ponta. Solte sobre a borda de um elemento para conectá-la."),
    cena!("caneta", "Caneta", "B", "Arraste para desenhar à mão livre. A barra da ferramenta ajusta a cor e a espessura."),
    cena!("marca_texto", "Marca-texto", "Shift + B", "Passe sobre uma frase para destacá-la com um traço translúcido."),
    cena!("borracha", "Borracha", "E", "Passe sobre um desenho para apagar o traço inteiro. Ctrl + Z desfaz a ação."),
    cena!("configuracoes", "Configurações", "", "Abra as categorias para ajustar a aparência, os controles e as integrações."),
    // Biblioteca
    cena!("novo", "Novo quadro", "", "Clique em +, digite um nome e confirme com Enter para abrir um quadro vazio."),
    cena!("abrir", "Abrir um quadro", "", "Clique na miniatura para continuar de onde parou. A roda do mouse percorre a biblioteca."),
    cena!("mais_quadro", "Opções do quadro", "", "Os três pontos do cartão abrem as ações daquele quadro."),
    cena!("renomear", "Renomear", "F2", "Escolha Renomear no cartão. No editor, dê dois cliques no nome ou use F2."),
    cena!("icone", "Escolher ícone", "", "Em Opções do quadro, escolha um dos ícones do Nexo como capa."),
    cena!("capa", "Imagem de capa", "", "Escolha uma imagem no computador para substituir a prévia do cartão."),
    cena!("restaurar", "Restaurar miniatura", "", "Retorne à prévia automática do conteúdo. O quadro fica intacto."),
    cena!("duplicar_quadro", "Duplicar quadro", "", "Crie uma cópia independente para testar mudanças sem editar o original."),
    cena!("exportar_quadro", "Exportar quadro", "", "Escolha o destino do arquivo .nexo. A cópia inclui as imagens e a cor de fundo."),
    cena!("excluir_quadro", "Excluir quadro", "", "Confira o nome antes de confirmar. A exclusão é permanente. Esc cancela."),
    cena!("ajuda", "Ajuda", "", "Abra o guia pelo ponto de interrogação. Use as abas, a roda e as setas para percorrer os exemplos."),
    cena!("inicio", "Configurações iniciais", "", "Nos três pontos à direita de +, escolha o lado do botão de fechar ou abra o feedback."),
    cena!("inverter", "Inverter botão de fechar o Nexo", "", "A chave troca a posição da marca e dos controles da biblioteca. A escolha fica salva."),
    cena!("sair", "Fechar o Nexo", "Alt + F4", "Passe o mouse sobre o isqueiro ao lado da marca e clique para fechar o aplicativo."),
    // Quadro
    cena!("voltar", "Voltar à biblioteca", "", "Use a seta à esquerda para salvar e voltar à biblioteca. O quadro é salvo automaticamente. Ctrl + S salva na hora."),
    cena!("desfazer", "Desfazer", "Ctrl + Z", "Desfaça uma ação. Durante a edição, o atalho desfaz a digitação."),
    cena!("refazer", "Refazer", "Ctrl + Y", "Recupere a última ação desfeita. A seta para a direita faz o mesmo."),
    cena!("centralizar", "Centralizar", "Ctrl + 0", "Traga o conteúdo para o centro da tela mantendo o zoom atual."),
    cena!("menos", "Diminuir zoom", "", "Use o botão de menos ou role para trás para enxergar uma área maior do quadro."),
    cena!("cem", "Restaurar zoom", "Ctrl + 1", "Clique na porcentagem para voltar a 100%. O zoom da interface é independente."),
    cena!("mais", "Aumentar zoom", "", "Use o botão de mais ou role para a frente sobre um detalhe para aproximá-lo."),
    cena!("enquadrar", "Enquadrar", "Ctrl + 2 / 3", "Ctrl + 2 ajusta a câmera à seleção. Ctrl + 3 enquadra todo o conteúdo."),
    cena!("multiplos", "Seleção múltipla", "Shift", "Arraste uma caixa com V. Use Shift + clique para adicionar ou retirar um item."),
    cena!("mover_grade", "Mover pela grade", "Setas", "Com uma seleção, mova os itens com encaixe. Sem seleção, navegue pelo quadro. Shift acelera a câmera."),
    cena!("camadas", "Camadas", "PgUp / PgDn", "PgUp sobe um nível e PgDn desce. Há cinco níveis. Pinos e cordas permanecem na frente."),
    cena!("grupo", "Agrupar", "Ctrl + G", "Selecione os elementos e agrupe. Use Ctrl + Shift + G para desagrupar."),
    cena!("bloquear", "Bloquear", "Ctrl + L", "Proteja a seleção contra movimento. Use o cadeado ou repita o atalho para desbloquear."),
    cena!("duplicar", "Duplicar", "Ctrl + D", "Duplique a seleção. Para posicionar a cópia diretamente, segure Alt e arraste."),
    cena!("copiar", "Copiar e colar", "Ctrl + C / V", "Copie com Ctrl + C ou recorte com Ctrl + X. Cole perto do cursor com Ctrl + V. Uma foto pode ser colada em outro aplicativo."),
    cena!("foco", "Modo de concentração", "Tab", "Oculte as barras e pressione Tab novamente para exibi-las. F11 alterna a tela cheia."),
    // Imagens
    cena!("importar_foto", "Inserir imagens", "Ctrl + V", "Cole uma imagem ou arraste fotos do Explorador. Na biblioteca, as imagens criam um novo quadro."),
    cena!("tamanho", "Redimensionar", "", "Selecione o item e arraste uma alça de canto. Em grupos, a escala preserva as proporções."),
    cena!("giro", "Girar", "Shift", "Arraste a alça circular. Segure Shift para girar em passos de 15 graus."),
    cena!("recorte", "Recortar", "Enter", "Dê dois cliques na imagem. Ajuste os limites pelas alças ou arraste o interior. Clique fora ou use Enter para aplicar."),
    cena!("cancelar_recorte", "Cancelar recorte", "Esc", "Use X ou Esc antes de confirmar para conservar o enquadramento anterior."),
    cena!("cantos", "Arredondar cantos", "", "Selecione uma única foto sem moldura e arraste o círculo do canto."),
    cena!("polaroid", "Moldura Polaroid", "", "Clique nas setas abaixo da foto para alternar entre a imagem simples e a moldura."),
    cena!("cor_moldura", "Cor da moldura", "", "Use o círculo de cor ao lado da troca para personalizar a moldura da Polaroid."),
    cena!("legenda", "Legenda", "", "Dê dois cliques na faixa inferior da Polaroid e digite. A legenda se ajusta ao espaço."),
    // Texto
    cena!("folha", "Nota ou papel", "", "Use o botão de troca embaixo da nota para alternar entre post-it e folha pautada."),
    cena!("cor_nota", "Cor da nota", "", "O círculo ao lado das setas muda a cor do papel. Cada estilo guarda a última escolha."),
    cena!("fonte", "Escolher fonte", "", "Abra a lista de fontes e digite para filtrar. Se faltar uma fonte, o Nexo preserva seu nome."),
    cena!("tamanho_fonte", "Tamanho da fonte", "", "Use menos e mais. Clique no número para digitar um valor ou arraste-o na horizontal."),
    cena!("estilos", "Mais opções", "", "Clique na caixa da barra de texto para mostrar ou recolher as opções de formatação."),
    cena!("negrito", "Negrito", "Ctrl + B", "Selecione um trecho e clique em N para deixá-lo em negrito."),
    cena!("italico", "Itálico", "Ctrl + I", "Use I para inclinar só o trecho selecionado."),
    cena!("sublinhado", "Sublinhado", "Ctrl + U", "Clique no S sublinhado para destacar o trecho com uma linha inferior."),
    cena!("tachado", "Tachado", "", "Clique no T riscado para traçar uma linha sobre o trecho selecionado."),
    cena!("alinhar", "Alinhamento", "", "Na linha desejada, clique para alternar entre esquerda, centro, direita e justificado."),
    cena!("marcadores", "Marcadores", "", "Transforme as linhas selecionadas em uma lista com marcadores."),
    cena!("numeracao", "Lista numerada", "", "Numere as linhas. Enter continua a lista durante a edição."),
    cena!("checklist", "Checklist", "", "Crie uma lista de tarefas e clique na caixa de cada linha para marcar ou desmarcar."),
    cena!("link", "Link", "Ctrl + clique", "Selecione o trecho, use Ctrl + K e informe um endereço HTTP ou HTTPS. Segure Ctrl e clique no link para abrir."),
    cena!("letras", "Cor do texto", "", "O círculo altera a cor das letras. Selecione um trecho antes de aplicar."),
    cena!("fundo_texto", "Fundo do texto", "", "O quadrado altera o fundo do bloco. Reduza a opacidade a zero para deixá-lo transparente."),
    cena!("palavras", "Editar palavras", "Ctrl + Shift", "Use Ctrl + Shift + setas para selecionar palavras e Ctrl + Backspace para apagar a palavra anterior."),
    // Conexões
    cena!("fixar", "Adicionar ou tirar pino", "", "Selecione o elemento e clique no alfinete. Desativar remove suas cordas. Ctrl + Z restaura a ação."),
    cena!("livre", "Mover pino", "", "Com V, arraste o próprio pino para mudar sua posição. As cordas o acompanham."),
    cena!("encaixe", "Nove posições", "Shift", "Durante o arraste do pino, segure Shift para encaixar nas bordas, nos cantos ou no centro."),
    cena!("automatico", "Borda automática", "", "No menu do pino, use o círculo tracejado para orientar a conexão pela borda do elemento."),
    cena!("tamanho_pino", "Tamanho do pino", "", "Arraste o número ou use os sinais de menos e mais. Uma seleção múltipla ajusta vários pinos."),
    cena!("cor_pino", "Cor do pino", "", "O círculo à direita muda a cor e a opacidade. A esfera multicolorida indica cores diferentes."),
    cena!("tipo", "Tipo de corda", "", "Use as setas opostas para trocar entre barbante e linha simples. Clique na ferramenta de corda para escolher o tipo antes de ligar."),
    cena!("lote", "Ligar vários pinos", "C", "Com C, arraste no fundo para cercar as origens. Clique no destino para ligar todas de uma só vez."),
    cena!("cortar", "Cortar corda", "Delete", "Selecione a corda e clique na tesoura à esquerda. Os pinos permanecem no lugar."),
    cena!("religar", "Religar uma ponta", "", "Arraste uma extremidade da corda até outro pino para trocar a ligação."),
    cena!("espessura", "Espessura", "", "Use menos e mais ou arraste o valor para ajustar a largura da corda, da linha ou do traço."),
    cena!("cor_traco", "Cor do traço", "", "Selecione o círculo de cor na barra da linha, corda ou caneta. A prévia muda enquanto você ajusta."),
    cena!("curvar", "Curvar", "", "Arraste a alça central da linha, seta ou corda simples para definir o caminho."),
    cena!("endireitar", "Endireitar", "", "A seta de retorno remove a curva. Se o caminho já for reto, o botão fica esmaecido."),
    cena!("ponta_esq", "Ponta inicial", "", "Clique no lado esquerdo da amostra de linha para adicionar ou remover a primeira ponta."),
    cena!("tracejado", "Tracejado", "", "Clique no meio da amostra para alternar entre traço contínuo e tracejado."),
    cena!("ponta_dir", "Ponta final", "", "Clique no lado direito da amostra de linha para adicionar ou remover a ponta final."),
    cena!("bordas", "Encaixar na borda", "", "Solte uma extremidade sobre uma borda. Para soltar os vínculos, arraste pelo corpo da linha."),
    // Ajustes
    cena!("categoria", "Categorias", "", "Abra ou recolha uma seção pela seta no título. Se precisar de espaço, role sobre o painel."),
    cena!("tema", "Tema claro", "", "Troque o tema da interface. A cor de fundo de cada quadro é independente."),
    cena!("grade", "Fundo e grade", "", "Use X para desligar, pontos para pontilhar ou linhas para mostrar a grade."),
    cena!("cores_fundo", "Cores do quadro", "", "O primeiro círculo muda o fundo. O segundo controla a grade ou os pontos quando estão ligados."),
    cena!("cor", "Seletor de cor", "", "Escolha o tom no círculo e o brilho na barra vertical. Clique fora para aplicar ou em X para cancelar."),
    cena!("opacidade", "Opacidade", "", "Arraste a barra horizontal até a transparência desejada. À direita, a cor fica opaca."),
    cena!("hex", "HEX e paletas", "", "Digite seis dígitos hexadecimais ou escolha uma cor rápida ou recente. Esc cancela."),
    cena!("grain", "Granulação", "", "Ative ou desative a textura sutil dos painéis."),
    cena!("ui", "Zoom da interface", "", "Use menos e mais para ajustar o tamanho dos controles. Clique no número para restaurar 100%."),
    cena!("transparencia", "Transparência ao passar", "", "Esmaeça pinos e cordas ao passar sobre um elemento. Use Intensidade para ajustar o efeito."),
    cena!("fisica", "Física do barbante", "", "Ligue o balanço do barbante ou mantenha a textura parada. A linha simples não tem física."),
    cena!("dicas", "Dicas dos controles", "", "Ative ou desative as explicações que aparecem ao manter o cursor sobre os controles."),
    cena!("dicas_animadas", "Dicas animadas", "", "Desative para ver apenas o nome e o atalho das ferramentas. A Ajuda continua disponível."),
    cena!("discord", "Discord Rich Presence", "", "Compartilhe sua atividade pelo Discord para computador. Clique em + para tentar a conexão novamente."),
    cena!("nome_discord", "Mostrar nome no Discord", "", "Ative para incluir o nome do quadro na atividade. Desative para manter o nome privado."),
    cena!("associar", "Associar .nexo", "", "Defina qual instalação abre quadros por duplo clique. Confira o caminho antes de confirmar uma troca."),
    cena!("feedback", "Enviar feedback", "", "Clique no inseto para abrir uma issue pública no GitHub. Revise o conteúdo antes de enviar."),
    cena!("png", "Exportar imagem", "", "Escolha a resolução, confirme e informe o destino do PNG. Use X para cancelar a exportação."),
    // Backup
    cena!("backup", "Backup local", "", "A nuvem abre as cópias locais. Os arquivos ficam no computador."),
    cena!("backup_exportar", "Exportar backup", "", "Use a seta para cima para guardar todos os quadros em um ZIP. Preferências pessoais ficam de fora."),
    cena!("backup_importar", "Importar backup", "", "Use a seta para baixo para importar um ZIP ou um quadro .nexo. Também é possível arrastá-los para a janela."),
    cena!("novo_backup", "Importar como novo", "", "No cartão de uma cópia automática, restaure um novo quadro preservando o original."),
    cena!("trocar_backup", "Substituir original", "", "Selecione as setas e confirme para restaurar a cópia. O quadro atual também recebe uma cópia de segurança."),
    cena!("apagar_backup", "Excluir cópia", "", "Clique no X e confira o nome antes de confirmar a exclusão permanente da cópia."),
    cena!("paginas", "Paginar cópias", "", "Use a seta da esquerda para voltar e a da direita para avançar nas cópias automáticas."),
    cena!("manter", "Manter o local", "", "Se houver um quadro com o mesmo nome, mantenha o arquivo atual sem substituí-lo."),
    cena!("substituir", "Substituir e guardar cópia", "", "Use a versão importada no lugar da local e guarde a versão anterior como cópia."),
    cena!("ambos", "Manter ambos", "", "Importe o quadro com outro nome para preservar as duas versões na biblioteca."),
    cena!("ignorar", "Ignorar quadro", "", "Pule este quadro e continue a importação dos outros arquivos."),
    cena!("confirmar", "Confirmar e cancelar", "", "O visto confirma a ação. O X cancela. Leia a pergunta antes de substituir ou excluir um quadro."),
];
