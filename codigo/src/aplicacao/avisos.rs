// Uma única região para mensagens da biblioteca, do quadro e dos diálogos.
use super::*;
use windows::Win32::Graphics::Direct2D::D2D1_LAYER_PARAMETERS1;

const DURACAO: f32 = 6.0;
const FADE: f32 = 0.24;
fn suavizar(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl App {
    pub(super) fn avisar(&mut self, texto: String, icone: usize) {
        self.message = Some(texto);
        self.aviso = Some((Instant::now(), icone));
    }
    pub(super) fn animando_aviso(&self) -> bool {
        self.settings.animacoes && self.aviso.is_some_and(|(inicio, _)| {
            let tempo = inicio.elapsed().as_secs_f32();
            tempo < FADE || (DURACAO - FADE..DURACAO).contains(&tempo)
        })
    }
    pub(super) fn concluir_aviso(&mut self) -> bool {
        if self
            .aviso
            .is_some_and(|(at, _)| at.elapsed().as_secs_f32() >= DURACAO)
        {
            self.message = None;
            self.aviso = None;
            return true;
        }
        false
    }
    pub(super) fn desenhar_aviso(&self) {
        // Uma falha de gravação não pode sumir por causa de uma confirmação mais recente.
        if let Some(erro) = self.storage.as_ref().and_then(|db| db.status().error) {
            self.cartao_aviso(&format!("Erro ao salvar · {erro}"), 16, 1.);
        } else if let (Some(m), Some((at, icone))) = (&self.message, self.aviso) {
            let t = at.elapsed().as_secs_f32();
            self.cartao_aviso(m, icone, suavizar(t.min(DURACAO - t) / FADE));
        } else if let Some(at) = self.library.confirmed {
            let t = at.elapsed().as_secs_f32();
            self.cartao_aviso("", 17, suavizar(t.min(1.8 - t) / 0.28));
        } else if !self.home() && self.save_fade.amount() > 0. {
            self.cartao_aviso(
                "",
                if self.backup_cloud { 11 } else { 10 },
                self.save_fade.amount(),
            );
        }
    }
    fn cartao_aviso(&self, m: &str, icone: usize, alfa: f32) {
        let alfa=if self.settings.animacoes {alfa}else{1.};
        if alfa <= 0. {
            return;
        }
        let v = self.view();
        let g = &self.graphics;
        let (largura, altura) = if m.is_empty() {
            (44., 44.)
        } else {
            let ideal = self.theme.hint_width(m).unwrap_or(350.) + 34.;
            let largura = ideal.clamp(112., 470.).min((v.x as f32 - 34.).max(90.));
            let linhas = (ideal / (largura - 40.)).ceil().clamp(1., 5.);
            (largura, (18. + 16. * linhas).max(44.))
        };
        // Mantém os botões de zoom livres, inclusive com a interface ampliada.
        let base = v.y as f32 - if self.home() || self.focus { 18. } else { 74. };
        let r = rect(v.x as f32 - largura - 18., base - altura, largura, altura);
        unsafe {
            g.context.PushLayer(
                &D2D1_LAYER_PARAMETERS1 {
                    contentBounds: rect(r.left - 2., r.top - 2., largura + 4., altura + 4.),
                    opacity: alfa,
                    ..Default::default()
                },
                None,
            );
            g.panel_radius(r, self.settings.grain, 12.);
            g.chalk_scaled(r.left + 22., r.top + altura / 2., icone, 0xf5f5f5, 1., 0.86);
            if !m.is_empty() {
                self.theme.text(
                    g,
                    m,
                    rect(r.left + 40., r.top + 4., largura - 50., altura - 8.),
                    7,
                    0xf5f5f5,
                );
            }
            g.context.PopLayer();
        }
    }
}
