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
        let largura = 316f32.min(self.view().x as f32 - 16.);
        let x = if self.settings.fechar_direita {
            self.botao_inicio(3).left
        } else {
            b.right - largura
        };
        rect(
            x.clamp(8., (self.view().x as f32 - largura - 8.).max(8.)),
            86.,
            largura,
            self.settings_rect().bottom - 86.,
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
            self.menu_scroll = 0.;
            self.ponteiro.aberto=false;
            self.menu_scale = None;
            if self.library.configurando {
                match crate::window::associated() {
                    Ok(on) => self.associated = on,
                    Err(err) => self.error(err),
                }
            }
            self.library.menu = None;
            self.library.backup_menu = false;
            self.library.confirm_copy = None;
            return true;
        }
        if !self.library.configurando {
            return false;
        }
        self.clique_config(p)
    }
    pub(super) fn desenhar_inicio(&self) {
        let g = &self.graphics;
        let b = self.botao_inicio(0);
        let mais = self.botao_inicio(1);
        let guia = self.botao_inicio(3);
        let sobre = inside(self.cursor, guia) && !self.modal() && !self.busy();
        g.round(guia, 9., if sobre { 0x343434 } else { 0x181818 }, 0x363636);
        g.chalk(guia.left + 22., 56., 35, 0xf2f2f2);
        g.round(
            mais,
            9.,
            if self.biblioteca_livre() && inside(self.cursor, mais) {
                0xd0d0d0
            } else {
                0xf2f2f2
            },
            0,
        );
        g.icon(mais.left + 22., 56., 7, 0x111111);
        g.divider(b.left - 12., 34., 44.);
        let fundo = if self.library.configurando || (!self.modal() && !self.busy() && inside(self.cursor, b)) {
            0x343434
        } else {
            0x181818
        };
        g.round(b, 9., fundo, 0x363636);
        // A biblioteca usa os mesmos três pontos da barra lateral, inclusive no tema claro.
        g.chalk(b.left + 22., 56., 10, 0xf2f2f2);
        if !self.library.configurando {
            return;
        }
        self.desenhar_configuracoes();
    }
}
