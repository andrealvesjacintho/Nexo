// Geometria compartilhada por desenho, cliques e dicas da biblioteca.
use super::*;
impl App {
    pub(in crate::app) fn botao_inicio(&self, id: usize) -> BoxF {
        let w = self.view().x as f32;
        let margem = (w / 2. - 184.).clamp(8., 50.);
        let x = if self.settings.fechar_direita {
            margem + 180.
        } else {
            w - margem - 44.
        };
        rect(x - [0., 68., 124., 180.][id], 34., 44., 44.)
    }
    pub(super) fn deslocamento_marca(&self) -> f32 {
        let w = self.view().x as f32;
        let margem = (w / 2. - 184.).clamp(8., 50.);
        if self.settings.fechar_direita {
            w - margem - 143.
        } else {
            margem - 50.
        }
    }
    pub(in crate::app) fn isqueiro(&self) -> BoxF {
        rect(self.deslocamento_marca() + 94., 39., 49., 52.)
    }
    pub(in crate::app) fn painel_inicio(&self) -> BoxF {
        let b = self.botao_inicio(0);
        let largura = 268f32.min(self.view().x as f32 - 16.);
        let x = if self.settings.fechar_direita {
            self.botao_inicio(3).left
        } else {
            b.right - largura
        };
        rect(
            x.clamp(8., (self.view().x as f32 - largura - 8.).max(8.)),
            86.,
            largura,
            96.,
        )
    }
    pub(super) fn controles_inicio(&mut self, p: Point) -> bool {
        if self.modal() || self.busy() {
            return false;
        }
        if inside(p, self.botao_inicio(3)) {
            self.library.configurando = false;
            self.library.backup_menu = false;
            self.library.confirm_copy = None;
            self.library.menu = None;
            self.tip.motion(false);
            self.ajuda = Some(ajuda::Guia::default());
            return true;
        }
        if inside(p, self.botao_inicio(0)) {
            self.library.configurando = !self.library.configurando;
            self.library.menu = None;
            self.library.backup_menu = false;
            self.library.confirm_copy = None;
            return true;
        }
        if !self.library.configurando {
            return false;
        }
        let b = self.painel_inicio();
        if inside(p, Self::botao_feedback(b, 0.)) {
            self.pedir_feedback();
        } else if !inside(p, b) {
            self.library.configurando = false;
        } else if p.y >= b.top as f64 + 44. && p.y < b.top as f64 + 86. {
            self.settings.fechar_direita = !self.settings.fechar_direita;
            write_settings(&self.library.folder, &self.settings);
            // Fecha o menu antes de mover a engrenagem para a outra ponta.
            self.library.configurando = false;
        }
        true
    }
    pub(super) fn desenhar_inicio(&self) {
        let g = &self.graphics;
        let b = self.botao_inicio(0);
        let mais = self.botao_inicio(1);
        let guia = self.botao_inicio(3);
        let sobre = inside(self.cursor, guia) && !self.modal();
        g.round(guia, 9., if sobre { 0x343434 } else { 0x181818 }, 0x363636);
        g.chalk(guia.left + 22., 56., if sobre { 35 } else { 34 }, 0xf2f2f2);
        g.round(
            mais,
            9.,
            if inside(self.cursor, mais) {
                0xd0d0d0
            } else {
                0xf2f2f2
            },
            0,
        );
        g.icon(mais.left + 22., 56., 7, 0x111111);
        g.divider(b.left - 12., 34., 44.);
        let fundo = if self.library.configurando || inside(self.cursor, b) {
            0x343434
        } else {
            0x181818
        };
        g.round(b, 9., fundo, 0x363636);
        // Contorno vetorial da engrenagem no mesmo peso dos ícones da barra.
        let x = b.left + 22.;
        let tinta = rgb(g.ui(0xf2f2f2));
        for k in 0..8 {
            let a = k as f64 * std::f64::consts::FRAC_PI_4;
            let ponta = |r: f64| Point::new(x as f64 + r * a.cos(), 56. + r * a.sin());
            g.line(ponta(7.), ponta(10.5), tinta, 3.5);
        }
        g.dot(x, 56., 8., g.ui(0xf2f2f2));
        g.dot(x, 56., 6.3, g.ui(fundo));
        g.dot(x, 56., 3.5, g.ui(0xf2f2f2));
        g.dot(x, 56., 2., g.ui(fundo));
        if !self.library.configurando {
            return;
        }
        let r = self.painel_inicio();
        let row = rect(r.left + 8., r.top + 44., r.right - r.left - 16., 42.);
        g.panel(r, self.settings.grain);
        self.desenhar_feedback(Self::botao_feedback(r, 0.), self.cursor);
        self.theme.text(
            g,
            "Configurações",
            rect(r.left + 16., r.top + 6., 220., 34.),
            1,
            0xffffff,
        );
        g.fill(
            rect(r.left + 12., r.top + 41., r.right - r.left - 24., 1.),
            rgb(g.ui(0x303030)),
        );
        if inside(self.cursor, row) {
            g.hover_round(row);
        }
        self.theme.text(
            g,
            "Fechar à direita",
            rect(r.left + 16., row.top, 170., 42.),
            0,
            0xe5e5e5,
        );
        let on = self.settings.fechar_direita;
        g.round(
            rect(r.right - 54., row.top + 12., 36., 18.),
            9.,
            if on { 0xeeeeee } else { 0x353535 },
            0,
        );
        g.dot(
            r.right - 45. + if on { 18. } else { 0. },
            row.top + 21.,
            6.,
            if on || self.settings.claro {
                g.ui(0x111111)
            } else {
                0xcccccc
            },
        );
    }
}
