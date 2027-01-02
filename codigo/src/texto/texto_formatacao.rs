// Barra de formatação e busca de fontes.
use super::*;
use crate::rich::Style;
use picker::Target;
// Margem simétrica em torno de cada divisor.
const GAP: f32 = 12.;
const WIDTH: [f32; 15] = [
    160., 32., 48., 32., 34., 34., 34., 34., 44., 42., 42., 58., 36., 36., 38.,
];
const HINTS: [&str; 15] = [
    "Fonte",
    "Diminuir",
    "Tamanho da fonte",
    "Aumentar",
    "Negrito · Ctrl+B",
    "Itálico · Ctrl+I",
    "Sublinhado · Ctrl+U",
    "Tachado",
    "Alinhamento",
    "Marcadores",
    "Lista numerada",
    "Link · Ctrl+K",
    "Cor do texto",
    "Fundo · 0% para transparente",
    "Lista de tarefas",
];
impl App {
    // Distribui os controles conforme a largura disponível.
    pub(super) fn buttons(&self) -> [BoxF; 17] {
        let split = self.view().x < 904.;
        let progress = self.text_slide.amount();
        // Seguir a caixa e inverter o lado quando a borda superior bloquear a barra.
        let mut b = self.bounds().unwrap_or_default();
        if let Some((_, _, h)) = self.rotation_handle() {
            b.top = b.top.min(h.y as f32 - 9.);
            b.bottom = b.bottom.max(h.y as f32 + 9.);
        }
        let v = self.view();
        let height = if split { 46. + 47. * progress } else { 46. };
        let mut y = if b.top - height > 78. {
            b.top - height - 6.
        } else {
            b.bottom + 66.
        };
        y = y.clamp(76., (v.y as f32 - height - 4.).max(76.));
        // Os índices 0 a 14 continuam compartilhados com os atalhos.
        let extra = (WIDTH[4..15].iter().sum::<f32>() + 4. * GAP) * progress;
        let w = WIDTH[..4].iter().sum::<f32>() + 2. * GAP + 40. + if split { 0. } else { extra };
        let center =
            |w: f32| ((b.left + b.right - w) / 2.).clamp(8., (v.x as f32 - w - 8.).max(8.));
        let start = center(w);
        let mut x = start;
        let mut out = [rect(0., 0., 0., 0.); 17];
        for n in 0..4 {
            if n == 1 {
                x += GAP;
            }
            out[n] = rect(x, y, WIDTH[n], 34.);
            x += WIDTH[n];
        }
        x += GAP;
        out[15] = rect(x, y, 40., 34.);
        out[16] = rect(start + w, y, 0., 34.);
        x = if split {
            center(extra) - GAP / 2.
        } else {
            x + 40.
        };
        let limit = x + extra;
        for n in [4,5,6,7,8,9,10,14,11,12,13] {
            if matches!(n, 4 | 8 | 11 | 12) {
                x += GAP;
            }
            let visible = x + WIDTH[n] <= limit + 0.01;
            out[n] = rect(
                x,
                y + if split { 47. } else { 0. },
                if visible { WIDTH[n] } else { 0. },
                34.,
            );
            x += WIDTH[n];
        }
        out
    }
    // Filtra as fontes instaladas pelo termo de busca.
    pub(super) fn filtered(&self) -> Vec<&str> {
        let q = self
            .writing
            .as_ref()
            .and_then(|e| e.font_search.as_ref())
            .map_or(String::new(), |s| s.to_lowercase());
        self.typeset
            .fonts
            .iter()
            .filter(|s| q.is_empty() || s.to_lowercase().contains(&q))
            .map(|s| s.as_str())
            .collect()
    }
    // Aplica a família selecionada no catálogo.
    fn select_font(&mut self, index: usize) {
        if let Some(name) = self.filtered().get(index) {
            let family = Arc::<str>::from(*name);
            self.mark(|s| Style {
                family: family.clone(),
                ..s
            });
            self.check_fonts();
        }
        self.writing.as_mut().unwrap().font_search = None;
    }
    // Atualiza a busca de fontes pelo caractere recebido.
    pub(super) fn search_char(&mut self, c: u16) {
        let e = self.writing.as_mut().unwrap();
        let q = e.font_search.as_mut().unwrap();
        match c {
            27 => e.font_search = None,
            13 => {
                let at = e.offset;
                self.select_font(at);
                return;
            }
            8 => {
                q.pop();
            }
            32..=65535 => {
                if let Some(ch) = char::from_u32(c as u32) {
                    q.push(ch)
                }
            }
            _ => return,
        }
        e.offset = 0;
    }
    // Navega pelos resultados da busca de fontes.
    pub(super) fn search_key(&mut self, key: u32) {
        let max = self.filtered().len().saturating_sub(1);
        let e = self.writing.as_mut().unwrap();
        match key {
            38 => e.offset = e.offset.saturating_sub(1),
            40 => e.offset = (e.offset + 1).min(max),
            _ => {}
        }
    }
    // Localiza o comando de formatação acionado.
    pub(super) fn toolbar_click(&mut self, p: Point) -> bool {
        let b = self.buttons();
        let e = self.writing.as_ref().unwrap();
        if e.font_search.is_some() {
            let r = rect(
                b[0].left,
                (b[0].bottom + 10.).min(self.view().y as f32 - 288.) + 42.,
                246.,
                8. * 29.,
            );
            if inside(p, rect(r.left + 6., r.top - 36., 234., 31.)) { return true; }
            if inside(p, r) {
                self.select_font(e.offset + ((p.y - r.top as f64) / 29.) as usize)
            } else {
                self.writing.as_mut().unwrap().font_search = None;
            }
            return true;
        }
        if inside(p, b[15]) {
            self.text_slide.flip();
            return true;
        }
        if let Some(n) = b[..15]
            .iter()
            .position(|&r| r.right > r.left && inside(p, r))
        {
            self.format_action(n);
            return true;
        }
        false
    }
    // Executa o comando de formatação pelo índice.
    pub(super) fn format_action(&mut self, n: usize) {
        let Some(e) = &self.writing else { return };
        let st = e.doc.selected_style();
        let bg = self
            .board()
            .image(e.id)
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .background;
        let r = self.buttons()[n];
        match n {
            0 => {
                let e = self.writing.as_mut().unwrap();
                e.font_search = Some(String::new());
                e.offset = self
                    .typeset
                    .fonts
                    .iter()
                    .position(|s| s == st.family.as_ref())
                    .unwrap_or(0);
            }
            1 | 3 => {
                let size = (st.size as i32 + if n == 1 { -1 } else { 1 }).clamp(1, 2048) as u16;
                self.mark(|s| Style { size, ..s })
            }
            2 => self.size_prompt(st.size),
            4 => self.mark(|s| Style {
                bold: !st.bold,
                ..s
            }),
            5 => self.mark(|s| Style {
                italic: !st.italic,
                ..s
            }),
            6 => self.mark(|s| Style {
                underline: !st.underline,
                ..s
            }),
            7 => self.mark(|s| Style {
                strike: !st.strike,
                ..s
            }),
            8 => self.update_doc(crate::rich::Document::alinhar),
            14 => self.update_doc(|d| d.lista(false, true)),
            9 | 10 => self.update_doc(|d| d.list(n == 10)),
            11 => {
                if e.doc.range().is_empty()
                    && let Some(url) = &st.link
                {
                    let d = &mut self.writing.as_mut().unwrap().doc;
                    while d.anchor > 0 && d.styles[d.anchor - 1].link.as_ref() == Some(url) {
                        d.anchor -= 1;
                    }
                    while d.caret < d.styles.len() && d.styles[d.caret].link.as_ref() == Some(url) {
                        d.caret += 1;
                    }
                }
                self.link_prompt(st.link.as_deref().unwrap_or("https://").to_owned())
            }
            12 => self.open_picker(r, st.ink, Target::Letters),
            13 => self.open_picker(
                r,
                if bg.alpha == 0. {
                    crate::model::Ink { alpha: 1., ..bg }
                } else {
                    bg
                },
                Target::Background,
            ),
            _ => self.finish_edit(),
        }
    }
    // Exibe os comandos de formatação da seleção.
    pub(super) fn draw_toolbar(&self) {
        let Some(e) = &self.writing else { return };
        let Some(t) = self.board().image(e.id).and_then(|i| i.text.as_ref()) else {
            return;
        };
        let s = e.doc.selected_style();
        let b = self.buttons();
        let g = &self.graphics;
        let theme = &self.theme;
        let size = s.size.to_string();
        let labels = [
            s.family.as_ref(),
            "−",
            &size,
            "+",
            "N",
            "I",
            "S",
            "T",
            "",
            "•  ≡",
            "1. ≡",
            "Link",
            "",
            "",
            "",
        ];
        let top = b[0].top;
        g.panel(
            rect(b[0].left - 6., top - 6., b[16].right - b[0].left + 12., 46.),
            self.settings.grain,
        );
        if b[4].top > top && b[4].right > b[4].left {
            g.panel(
                rect(
                    b[4].left - 6. - GAP / 2.,
                    b[4].top - 6.,
                    (WIDTH[4..15].iter().sum::<f32>() + 4. * GAP) * self.text_slide.amount() + 12.,
                    46.,
                ),
                self.settings.grain,
            );
        }
        let plus = b[15];
        g.divider(plus.left - GAP / 2., top - 6., 46.);
        g.icon(
            plus.left + 20.,
            top + 17.,
            18, // A caixa também recolhe as opções.
            0xffffff,
        );
        for (n, &r) in b[..15].iter().enumerate() {
            if r.right <= r.left {
                continue;
            }
            if matches!(n, 1 | 8 | 11 | 12) || (n == 4 && r.top == top) {
                g.divider(r.left - GAP / 2., r.top - 6., 46.);
            }
            let active = match n {
                0 => e.font_search.is_some(),
                4 => s.bold,
                5 => s.italic,
                6 => s.underline,
                7 => s.strike,
                11 => s.link.is_some(),
                _ => false,
            };
            let hover = inside(self.cursor, r) && !self.modal();
            if hover || active || matches!(n, 0 | 2) {
                g.round(
                    rect(r.left + 1., r.top + 1., WIDTH[n] - 2., 32.),
                    6.,
                    if active {
                        0xeeeeee
                    } else if hover {
                        0x303030
                    } else {
                        0x1e1e1e
                    },
                    0,
                );
            }
            let c = if active { 0x101010 } else { 0xeeeeee };
            let off = if n == 12 || n == 13 {
                let ink = if n == 12 {
                    self.preview_ink().unwrap_or(s.ink)
                } else {
                    t.background
                };
                // A forma diferencia tinta e fundo mesmo com a mesma cor.
                if n == 12 {
                    g.dot(r.left + 18., r.top + 17., 9., 0x707070);
                    g.dot(r.left + 18., r.top + 17., 8., ink.rgb);
                } else {
                    g.round_raw(
                        rect(r.left + 10., r.top + 9., 16., 16.),
                        4.,
                        ink.rgb,
                        0x707070,
                    );
                }
                if ink.alpha == 0. {
                    g.line(
                        Point::new((r.left + 13.) as f64, (r.top + 22.) as f64),
                        Point::new((r.left + 23.) as f64, (r.top + 12.) as f64),
                        rgb(g.ui(0xffffff)),
                        1.3,
                    );
                }
                26.
            } else {
                10.
            };
            if matches!(n, 1 | 3) {
                g.icon(
                    (r.left + r.right) / 2.,
                    r.top + 17.,
                    if n == 1 { 8 } else { 7 },
                    0xffffff,
                );
            } else if n == 14 {
                // O botão da checklist usa o visto do Nexo nos dois temas.
                let x=(r.left+r.right)*0.5;
                let y=r.top+17.;
                g.round(rect(x-8.,y-8.,16.,16.),4.,0xeeeeee,0);
                let cor=rgb(g.ui(0x101010));
                let meio=Point::new((x-1.) as _,(y+3.) as _);
                g.line(Point::new((x-4.5) as _,(y-0.5) as _),meio,cor,2.);
                g.line(meio,Point::new((x+4.5) as _,(y-3.) as _),cor,2.);
                for (dx,dy) in [(-4.5,-0.5),(-1.,3.),(4.5,-3.)] {
                    g.dot_alpha(x+dx,y+dy,1.,cor);
                }
            } else if n == 11 {
                theme.text(g, labels[n], r, 6, c);
            } else if n == 2 {
                // Usa o campo inteiro para centralizar também valores com vários dígitos.
                theme.text(g, labels[n], r, 6, c);
            } else {
                theme.text(
                    g,
                    labels[n],
                    rect(
                        r.left + off,
                        r.top,
                        WIDTH[n] - off - if n == 0 { 22. } else { 3. },
                        34.,
                    ),
                    if matches!(n, 0 | 8 | 12 | 13) { 0 } else { 1 },
                    c,
                );
            }
            if n == 8 {
                // Quatro traços indicam o alinhamento sem depender de uma fonte de ícones.
                for j in 0..4 {
                    let w = if e.doc.alinhamento()==3 || j % 2 == 0 { 20. } else { 13. };
                    g.fill(
                        rect(
                            r.left + 12. + (20. - w) * e.doc.alinhamento().min(2) as f32 * 0.5,
                            r.top + 10. + j as f32 * 4.,
                            w,
                            1.8,
                        ),
                        rgb(g.ui(c)),
                    );
                }
            }

            if n == 6 || n == 7 {
                g.fill(
                    rect(r.left + 9., r.top + if n == 6 { 25. } else { 18. }, 12., 1.),
                    rgb(g.ui(c)),
                );
            }
            if hover && e.font_search.is_none() {
                self.draw_hint(HINTS[n], r, b[16].bottom + 12.);
            }
        }
        if let Some(q) = &e.font_search {
            let x = b[0].left;
            let y = (b[0].bottom + 10.).min(self.view().y as f32 - 288.);
            g.panel(rect(x, y, 246., 282.), false);
            // A busca já recebe as teclas ao abrir. O cursor acompanha o fim da consulta.
            g.round(rect(x + 6., y + 6., 234., 31.), 6., 0x1e1e1e, 0x363636);
            let largura = theme.name_width(&q.encode_utf16().collect::<Vec<_>>());
            let inicio = x + 16. - (largura - 212.).max(0.);
            unsafe {
                g.context.PushAxisAlignedClip(
                    &rect(x + 14., y + 6., 218., 31.),
                    windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_ALIASED,
                );
            }
            if q.is_empty() {
                theme.text(g, "Buscar fonte", rect(x + 20., y + 6., 208., 31.), 1, 0xbdbdbd);
            } else {
                theme.text(g, q, rect(inicio, y + 6., 8192., 31.), 1, 0xffffff);
            }
            g.fill(rect(inicio + largura, y + 13., 1.4, 17.), rgb(g.ui(0xffffff)));
            unsafe { g.context.PopAxisAlignedClip(); }
            let fonts = self.filtered();
            for (n, name) in fonts.iter().skip(e.offset).take(8).enumerate() {
                let row = rect(x + 6., y + 42. + n as f32 * 29., 234., 29.);
                if !self.modal() && inside(self.cursor, row) {
                    g.hover_round(row);
                } else if n==0 {
                    g.round(row,5.,0x202020,0);
                }
                theme.font_sample(g,name,rect(x + 14., row.top, 216., 29.));
            }
            if fonts.is_empty() {
                theme.text(
                    g,
                    "Nenhuma fonte encontrada",
                    rect(x + 14., y + 44., 220., 32.),
                    0,
                    0xbdbdbd,
                );
            }
        }
    }
}
