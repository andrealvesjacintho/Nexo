// O mesmo reprodutor atende às dicas da barra e ao guia da biblioteca.
use super::*;
use windows::Win32::{
    Graphics::Imaging::*,
    System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
};

pub(super) struct Exemplo {
    pub titulo: &'static str,
    pub tecla: &'static str,
    pub dica: &'static str,
    pub gif: &'static [u8],
}
pub(super) const EXEMPLOS: &[Exemplo] = &[
    Exemplo {
        titulo: "Selecionar",
        tecla: "V",
        dica: "Clique para selecionar. Arraste o elemento para mudar sua posição.",
        gif: include_bytes!("../../../recursos/dicas/selecionar.gif"),
    },
    Exemplo {
        titulo: "Mover quadro",
        tecla: "H",
        dica: "Arraste o fundo para percorrer o quadro sem mover os elementos.",
        gif: include_bytes!("../../../recursos/dicas/mover.gif"),
    },
    Exemplo {
        titulo: "Pino",
        tecla: "P",
        dica: "Clique em um elemento para fixar um pino. Arraste o pino para reposicioná-lo.",
        gif: include_bytes!("../../../recursos/dicas/pino.gif"),
    },
    Exemplo {
        titulo: "Corda",
        tecla: "C",
        dica: "Clique na origem e depois no destino. Os pinos que faltam aparecem com a corda.",
        gif: include_bytes!("../../../recursos/dicas/corda.gif"),
    },
    Exemplo {
        titulo: "Texto",
        tecla: "T",
        dica: "Clique para escrever. Arraste para definir a largura da caixa de texto.",
        gif: include_bytes!("../../../recursos/dicas/texto.gif"),
    },
    Exemplo {
        titulo: "Nota",
        tecla: "N",
        dica: "Clique no quadro e escreva. Use o botão de troca para alternar entre nota e papel.",
        gif: include_bytes!("../../../recursos/dicas/nota.gif"),
    },
    Exemplo {
        titulo: "Linha",
        tecla: "L",
        dica: "Arraste entre dois pontos. Segure Shift para traçar na horizontal ou na vertical.",
        gif: include_bytes!("../../../recursos/dicas/linha.gif"),
    },
    Exemplo {
        titulo: "Seta",
        tecla: "A",
        dica: "Arraste na direção da ponta. Solte sobre a borda de um elemento para conectá-la.",
        gif: include_bytes!("../../../recursos/dicas/seta.gif"),
    },
    Exemplo {
        titulo: "Caneta",
        tecla: "B",
        dica: "Arraste para desenhar à mão livre. A barra da ferramenta ajusta a cor e a espessura.",
        gif: include_bytes!("../../../recursos/dicas/caneta.gif"),
    },
    Exemplo {
        titulo: "Marca-texto",
        tecla: "Shift + B",
        dica: "Passe sobre uma frase para destacá-la com um traço translúcido.",
        gif: include_bytes!("../../../recursos/dicas/marca_texto.gif"),
    },
    Exemplo {
        titulo: "Borracha",
        tecla: "E",
        dica: "Passe sobre um desenho para apagar o traço inteiro. Ctrl + Z desfaz a ação.",
        gif: include_bytes!("../../../recursos/dicas/borracha.gif"),
    },
    Exemplo {
        titulo: "Configurações",
        tecla: "",
        dica: "Abra as categorias para ajustar a aparência, os controles e as integrações.",
        gif: include_bytes!("../../../recursos/dicas/configuracoes.gif"),
    },
];

// Os GIFs são internos, sem áudio, com quadros completos a 25 fps.
// Só o quadro exibido fica em uma textura do Direct2D.
const PASSO: u64 = 40;
pub(super) struct Reproducao {
    pub id: usize,
    pub inicio: Instant,
    fonte: IWICBitmapDecoder,
    wic: IWICImagingFactory,
    pub quantidade: u32,
    pub indice: u32,
    pub imagem: ID2D1Bitmap1,
}
impl Reproducao {
    pub(super) fn abrir(g: &Graphics, id: usize) -> Result<Self> {
        unsafe {
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream = wic.CreateStream()?;
            stream.InitializeFromMemory(EXEMPLOS[id].gif)?;
            let fonte = wic.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnLoad,
            )?;
            let quantidade = fonte.GetFrameCount()?;
            anyhow::ensure!(quantidade > 0, "Demonstração sem quadros");
            let imagem = Self::textura(g, &wic, &fonte, 0)?;
            Ok(Self {
                id,
                inicio: Instant::now(),
                fonte,
                wic,
                quantidade,
                indice: 0,
                imagem,
            })
        }
    }
    fn textura(
        g: &Graphics,
        wic: &IWICImagingFactory,
        fonte: &IWICBitmapDecoder,
        indice: u32,
    ) -> Result<ID2D1Bitmap1> {
        unsafe {
            let quadro = fonte.GetFrame(indice)?;
            let conversor = wic.CreateFormatConverter()?;
            conversor.Initialize(
                &quadro,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.,
                WICBitmapPaletteTypeCustom,
            )?;
            Ok(g.context.CreateBitmapFromWicBitmap(&conversor, None)?)
        }
    }
    fn tempo(&self) -> u64 {
        self.inicio.elapsed().as_millis() as u64
    }
    fn alvo(&self) -> u32 {
        (self.tempo() / PASSO % self.quantidade as u64) as u32
    }
    pub(super) fn espera(&self) -> u32 {
        (PASSO - self.tempo() % PASSO) as u32
    }
    pub(super) fn atualizar(&mut self, g: &Graphics) -> Result<()> {
        let n = self.alvo();
        if self.indice != n {
            self.imagem = Self::textura(g, &self.wic, &self.fonte, n)?;
            self.indice = n;
        }
        Ok(())
    }
}
impl App {
    fn alvo_exemplo(&self) -> Option<usize> {
        if self.offscreen
            || self.home()
            || self.busy()
            || self.focus
            || self.modal()
            || self.dragging()
            || self.menu
            || self.cord_menu
            || self.popup != 0
            || !self.settings.tips
            || !self.settings.dicas_animadas
            || !self.tip.visible
        {
            return None;
        }
        let y = self.sidebar() + 6.;
        (0..12).find(|&k| {
            inside(
                self.cursor,
                rect(
                    23.,
                    y + k as f32 * self.step_tool(),
                    40.,
                    self.step_tool() - 2.,
                ),
            )
        })
    }
    pub(super) fn atualizar_exemplo(&mut self) {
        let Some(id) = self.alvo_exemplo() else {
            self.exemplo = None;
            return;
        };
        if let Some(a) = &mut self.exemplo
            && a.id == id
        {
            if a.atualizar(&self.graphics).is_err() {
                self.exemplo = None
            }
        } else {
            self.exemplo = Reproducao::abrir(&self.graphics, id).ok();
        }
    }
    pub(super) fn proxima_cena(&self) -> bool {
        self.exemplo.as_ref().is_some_and(|a| a.indice != a.alvo())
    }
    pub(super) fn mostrar_exemplo(&self) {
        let Some(a) = &self.exemplo else { return };
        let e = &EXEMPLOS[a.id];
        let g = &self.graphics;
        let v = self.view();
        let w = (v.x as f32 - 106.).min(288.);
        let h = w * 156. / 288.;
        let total = h + 104.;
        let centro = self.sidebar() + 6. + (a.id as f32 + 0.5) * self.step_tool();
        let topo = (centro - total / 2.).clamp(8., (v.y as f32 - total - 8.).max(8.));
        let x = 82.;
        g.panel_radius(rect(x, topo, w + 16., total), self.settings.grain, 12.);
        g.bitmap(&a.imagem, rect(x + 8., topo + 8., w, h), 1.);
        let base = topo + h + 14.;
        self.theme
            .text(g, e.titulo, rect(x + 16., base, w - 72., 28.), 1, 0xffffff);
        if !e.tecla.is_empty() {
            let k = self.theme.hint_width(e.tecla).unwrap_or(50.);
            let tecla = rect(x + w - k, base + 2., k, 24.);
            g.round(tecla, 6., 0x242424, 0x363636);
            self.theme.text(g, e.tecla, tecla, 6, 0xf2f2f2);
        }
        self.theme.text(
            g,
            e.dica,
            rect(x + 16., base + 28., w - 16., 50.),
            7,
            0xdddddd,
        );
    }
}
