// O guia lista somente demonstrações. A barra usa o primeiro grupo, sem o botão de ajustes.
// Um quadro do GIF original dura 40 ms. O reprodutor acelera apenas as demonstrações.
pub const PASSO_DEMO_MS: u64 = 25;

pub struct Exemplo {
    pub icone: usize,
    pub titulo: &'static str,
    pub tecla: &'static str,
    pub dica: &'static str,
    pub gif: &'static [u8],
}

pub const GRUPOS: &[(&str, usize, usize)] = &[
    ("Ferramentas", 0, 11),
    ("Seleção", 11, 3),
    ("Imagens", 14, 3),
    ("Texto", 17, 2),
    ("Conexões", 19, 4),
];
pub const FERRAMENTAS: usize = GRUPOS[0].2;

// A descompressão acontece uma vez por troca de cena. Não há acesso a arquivos no uso.
impl Exemplo {
    pub fn dados(&self) -> Option<Vec<u8>> {
        miniz_oxide::inflate::decompress_to_vec_with_limit(self.gif, 4 * 1024 * 1024).ok()
    }
}
macro_rules! cena {
    ($icone:literal, $arquivo:literal, $titulo:literal, $tecla:literal, $dica:literal) => {
        Exemplo {
            icone: $icone, titulo: $titulo, tecla: $tecla, dica: $dica,
            gif: include_bytes!(concat!(env!("OUT_DIR"), "/dicas/", $arquivo, ".gif"))
        }
    };
}
pub static EXEMPLOS: &[Exemplo] = &[
    // Ferramentas
    cena!(0, "selecionar", "Selecionar", "V", "Arraste para mover, use os cantos para redimensionar e dê dois cliques na imagem para recortar."),
    cena!(1, "mover", "Mover quadro", "H", "Arraste para navegar. Também vale o botão direito, o do meio ou Espaço e arraste."),
    cena!(2, "pino", "Pino", "P", "Clique em vários pontos do mesmo elemento. Ao sair dele, a seleção volta a ficar ativa."),
    cena!(3, "corda", "Corda", "C", "Clique na origem e depois no destino. Com vários pinos, vale o mais próximo do cursor."),
    cena!(13, "texto", "Texto", "T", "Clique para escrever ou arraste para definir a largura da caixa antes de digitar."),
    cena!(12, "nota", "Nota", "N", "Clique, escreva e use as duas setas para trocar o post-it por uma folha pautada."),
    cena!(14, "linha", "Linha", "L", "Segure Shift para alinhar a linha. Arraste a alça central para curvá-la."),
    cena!(15, "seta", "Seta", "A", "Arraste entre duas bordas para ligar os elementos. Para curvar a seta, arraste a alça central."),
    cena!(20, "caneta", "Caneta", "B", "Arraste para desenhar à mão livre. A barra da ferramenta ajusta a cor e a espessura."),
    cena!(26, "marca_texto", "Marca-texto", "Shift + B", "Passe sobre uma frase para destacá-la com um traço translúcido."),
    cena!(23, "borracha", "Borracha", "E", "Arraste sobre os rabiscos. Cada traço tocado é apagado por inteiro. Ctrl + Z desfaz."),
    // Seleção
    cena!(0, "multiplos", "Seleção múltipla", "Shift", "Arraste uma caixa com V. Use Shift + clique para adicionar ou retirar um item."),
    cena!(19, "grupo", "Agrupar", "Ctrl + G", "Selecione os elementos e agrupe. Use Ctrl + Shift + G para desagrupar."),
    cena!(27, "camadas", "Camadas", "PgUp / PgDn", "PgUp sobe uma camada e PgDn desce. Pinos e cordas ficam por cima das cinco camadas."),
    // Imagens
    cena!(32, "recorte", "Recortar", "Enter", "Dê dois cliques na imagem. Ajuste os limites pelas alças ou arraste o interior. Clique fora ou use Enter para aplicar."),
    cena!(24, "cantos", "Arredondar cantos", "", "Selecione uma única foto sem moldura e arraste o círculo do canto."),
    cena!(27, "polaroid", "Moldura Polaroid", "", "Clique nas setas abaixo da foto para alternar entre a imagem simples e a moldura."),
    // Texto
    cena!(17, "checklist", "Checklist", "", "Crie uma lista de tarefas e clique na caixa de cada linha para marcar ou desmarcar."),
    cena!(13, "link", "Link", "Ctrl + clique", "Selecione o trecho, use Ctrl + K e informe um endereço HTTP ou HTTPS. Segure Ctrl e clique no link para abrir."),
    // Conexões
    cena!(9, "encaixe", "Nove posições", "Shift", "Arraste o pino e segure Shift. Solte o botão do mouse na posição destacada e depois solte Shift."),
    cena!(3, "lote", "Ligar vários pinos", "C", "Com C, arraste no fundo para cercar as origens. Clique no destino para ligar todas de uma só vez."),
    cena!(27, "religar", "Religar uma ponta", "", "Arraste uma extremidade da corda até outro pino para trocar a ligação."),
    cena!(15, "bordas", "Encaixar na borda", "", "Solte uma extremidade sobre uma borda. Para soltar os vínculos, arraste pelo corpo da linha."),
];
