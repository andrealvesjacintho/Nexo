// Guia da biblioteca. Uma única seleção controla a lista, o texto e a reprodução.
use super::{
    demos::{EXEMPLOS, GRUPOS},
    *,
};
use windows_numerics::Matrix3x2;
const L: f32 = 752.;
const H: f32 = 500.;
// A primeira aba mostra as onze ferramentas sem esconder a borracha.
const VISIVEIS: usize = 11;
const LINHA: f32 = 30.;
#[derive(Copy, Clone, Default)]
pub(super) struct Guia {
    pub indice: usize,
    pub topo: usize,
}
impl Guia {
    fn grupo(self) -> usize {
        GRUPOS
            .partition_point(|&(_, inicio, _)| inicio <= self.indice)
            .saturating_sub(1)
    }
    fn selecionar(&mut self, indice: usize) {
        self.indice = indice.min(EXEMPLOS.len() - 1);
        let (_, inicio, n) = GRUPOS[self.grupo()];
        self.topo = self
            .topo
            .clamp(inicio, inicio + n.saturating_sub(VISIVEIS))
            .min(self.indice)
            .max((self.indice + 1).saturating_sub(VISIVEIS));
    }
    fn posicao(v: Point) -> (f32, f32, f32) {
        let k = ((v.x as f32 - 16.) / L)
            .min((v.y as f32 - 16.) / H)
            .clamp(0.05, 1.);
        ((v.x as f32 / k - L) / 2., (v.y as f32 / k - H) / 2., k)
    }
    // A mesma transformação é usada para o desenho e para todos os alvos.
    fn area(p: Point, v: Point) -> Point {
        let (x, y, k) = Self::posicao(v);
        Point::new(p.x / k as f64 - x as f64, p.y / k as f64 - y as f64)
    }
    fn aba(i: usize) -> BoxF {
        let largura = (L - 32.) / GRUPOS.len() as f32;
        rect(16. + largura * i as f32, 65., largura - 2., 34.)
    }
    fn linha(i: usize) -> BoxF {
        rect(16., 117. + LINHA * i as f32, 235., LINHA - 2.)
    }
    fn seta(i: usize) -> BoxF {
        rect(644. + 47. * i as f32, 446., 42., 36.)
    }
}
impl App {
    pub fn ajuda_aberta(&self) -> bool {
        self.ajuda.is_some()
    }
    pub fn tecla_ajuda(&mut self, tecla: u32) {
        if tecla == 27 {
            self.ajuda = None;
            self.exemplo = None;
            return;
        }
        let Some(a) = &mut self.ajuda else { return };
        let (_, ini, n) = GRUPOS[a.grupo()];
        let indice = match tecla {
            37 | 38 => a.indice.saturating_sub(1),
            39 | 40 => a.indice + 1,
            33 => a.indice.saturating_sub(VISIVEIS),
            34 => a.indice + VISIVEIS,
            36 => ini,
            35 => ini + n - 1,
            _ => return,
        };
        a.selecionar(indice);
    }
    pub fn rolar_ajuda(&mut self, p: Point, delta: i16) -> bool {
        let v = self.view();
        let Some(a) = &mut self.ajuda else {
            return false;
        };
        if delta == 0 {
            return true;
        }
        let (_, ini, n) = GRUPOS[a.grupo()];
        if n > VISIVEIS && inside(Guia::area(p, v), rect(10., 109., 253., 378.)) {
            a.topo = a
                .topo
                .saturating_add_signed(-2 * delta.signum() as isize)
                .clamp(ini, ini + n.saturating_sub(VISIVEIS));
        } else {
            self.tecla_ajuda(if delta > 0 { 37 } else { 39 });
        }
        true
    }
    pub(super) fn clique_ajuda(&mut self, p: Point) -> bool {
        let v = self.view();
        if let Some(a) = &mut self.ajuda {
            let q = Guia::area(p, v);
            if !inside(q, rect(0., 0., L, H)) || inside(q, rect(695., 10., 45., 43.)) {
                self.tecla_ajuda(27);
            } else if let Some(i) = (0..GRUPOS.len()).find(|&i| inside(q, Guia::aba(i))) {
                a.topo = GRUPOS[i].1;
                a.selecionar(a.topo);
            } else if let Some(i) = (0..VISIVEIS).find(|&i| inside(q, Guia::linha(i))) {
                let (_, ini, n) = GRUPOS[a.grupo()];
                if a.topo + i < ini + n {
                    a.selecionar(a.topo + i);
                }
            } else if let Some(i) = (0..2).find(|&i| inside(q, Guia::seta(i))) {
                self.tecla_ajuda(if i == 0 { 37 } else { 39 });
            }
            return true;
        }
        false
    }
    pub(super) fn desenhar_ajuda(&self) {
        let Some(a) = self.ajuda else { return };
        let v = self.view();
        let g = &self.graphics;
        let t = &self.theme;
        let (x, y, k) = Guia::posicao(v);
        let cursor = Guia::area(self.cursor, v);
        let secao = a.grupo();
        let (_, ini, n) = GRUPOS[secao];
        let mut antiga = Matrix3x2::default();
        g.fill(
            rect(0., 0., v.x as f32, v.y as f32),
            color(0., 0., 0., 0.52),
        );
        unsafe {
            g.context.GetTransform(&mut antiga);
            g.context.SetTransform(&Matrix3x2 {
                M11: antiga.M11 * k,
                M22: antiga.M22 * k,
                M31: antiga.M31 + x * k * antiga.M11,
                M32: antiga.M32 + y * k * antiga.M22,
                ..antiga
            });
        }
        g.panel_radius(rect(0., 0., L, H), self.settings.grain, 15.);
        g.chalk(34., 32., 34, 0xf2f2f2);
        t.text(g, "Ajuda do Nexo", rect(57., 8., 400., 46.), 5, 0xffffff);
        t.text(
            g,
            "Esc para fechar",
            rect(598., 14., 103., 35.),
            4,
            0xbebebe,
        );
        if inside(cursor, rect(695., 10., 45., 43.)) {
            g.round(rect(698., 13., 38., 37.), 8., 0x262626, 0);
        }
        g.chalk(717., 31., 16, 0xffffff);
        let pintar = |b: BoxF, ativo: bool| {
            if ativo || inside(cursor, b) {
                g.round(b, 7., if ativo { 0x343434 } else { 0x212121 }, 0);
            }
        };
        for (i, &(nome, _, _)) in GRUPOS.iter().enumerate() {
            let b = Guia::aba(i);
            pintar(b, secao == i);
            t.text(g, nome, b, 6, if secao == i { 0xffffff } else { 0xcccccc });
        }
        for i in 0..VISIVEIS.min(ini + n - a.topo) {
            let indice = i + a.topo;
            let b = Guia::linha(i);
            pintar(b, a.indice == indice);
            // Os números vêm do mesmo conjunto de ícones usado na barra lateral.
            g.chalk_scaled(b.left + 17., (b.top + b.bottom) / 2., EXEMPLOS[indice].icone,
                0xf2f2f2, if indice == a.indice { 1. } else { 0.82 }, 0.77);
            t.text(
                g,
                EXEMPLOS[indice].titulo,
                rect(b.left + 35., b.top, 195., b.bottom - b.top),
                0,
                if indice == a.indice {
                    0xffffff
                } else {
                    0xdddddd
                },
            );
        }
        if n > VISIVEIS {
            let h = LINHA * VISIVEIS as f32;
            g.round(rect(256., 117., 3., h), 1.5, 0x212121, 0);
            g.round(
                rect(
                    256.,
                    117. + h * (a.topo - ini) as f32 / n as f32,
                    3.,
                    h * VISIVEIS as f32 / n as f32,
                ),
                1.5,
                0xbebebe,
                0,
            );
        }
        t.text(
            g,
            "Use as setas ou a roda do mouse",
            rect(25., 450., 230., 28.),
            4,
            0xbebebe,
        );
        let e = &EXEMPLOS[a.indice];
        let tela = rect(279., 117., 450., 243.75);
        if let Some(cena) = &self.exemplo
            && cena.id == a.indice
        {
            g.bitmap(&cena.imagem, tela, 1.);
        } else {
            g.round(tela, 8., 0x181818, 0);
            t.text(g, "Demonstração indisponível", tela, 6, 0xcccccc);
        }
        let y = 368.;
        let w = if e.tecla.is_empty() { 449. } else { 302. };
        t.text(g, e.titulo, rect(280., y, w, 31.), 1, 0xffffff);
        if !e.tecla.is_empty() {
            let w = t.hint_width(e.tecla).unwrap_or(126.).min(144.);
            let b = rect(728. - w, y + 3., w, 24.);
            self.tecla_dica(b, e.tecla);
        }
        t.text(g, e.dica, rect(280., y + 29., 449., 47.), 7, 0xdddddd);
        t.text(
            g,
            &format!("{}  /  {}", a.indice + 1, EXEMPLOS.len()),
            rect(280., 448., 168., 30.),
            0,
            0xbebebe,
        );
        for i in 0..2 {
            let b = Guia::seta(i);
            let ok = if i == 0 {
                a.indice != 0
            } else {
                a.indice + 1 < EXEMPLOS.len()
            };
            g.round(
                b,
                8.,
                if ok && inside(cursor, b) {
                    0x343434
                } else {
                    0x212121
                },
                0,
            );
            let d = if i == 0 { -1. } else { 1. };
            let x = (b.left + 21.) as f64;
            for signo in [-1., 1.] {
                g.line(
                    Point::new(x - 3. * d, 464. + signo * 6.),
                    Point::new(x + 3. * d, 464.),
                    rgb(g.ui(if ok { 0xf2f2f2 } else { 0x404040 })),
                    1.7,
                );
            }
        }
        unsafe {
            g.context.SetTransform(&antiga);
        }
    }
}
