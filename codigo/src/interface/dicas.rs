// As coordenadas lógicas também orientam o cursor de mão do Windows.
use super::*;
type Hint = Option<(BoxF, &'static str)>;
fn row(p: Point, b: BoxF, buttons: &[(f32, &'static str)]) -> Hint {
    if !inside(p, b) {
        return None;
    }
    let mut start = b.left;
    for &(end, label) in buttons {
        let right = (b.left + end).min(b.right);
        if (p.x as f32) < right {
            return (!label.is_empty()).then_some((
                rect(
                    start + 2.,
                    b.top + 2.,
                    (right - start - 4.).max(1.),
                    b.bottom - b.top - 4.,
                ),
                label,
            ));
        }
        start = right;
    }
    None
}
impl App {
    pub fn hint_at(&self, p: Point) -> Hint {
        if self.busy() || self.dragging() {
            return None;
        }
        if self.png.open {
            let r = self.png_box();
            let close = rect(r.left + 372., r.top + 6., 44., 44.);
            if inside(p, close) {
                return Some((close, "Cancelar exportação"));
            }
            let ok = rect(r.left + 350., r.top + 264., 58., 42.);
            return (!self.exporting() && inside(p, ok)).then_some((ok, "Salvar imagem"));
        }
        if let Some(q) = &self.picker {
            let b = q.r;
            let x = rect(b.right - 68., b.top + 2., 42., 40.);
            if inside(p, x) {
                return Some((x, "Cancelar alteração"));
            }
            let a = rect(b.left + 12., b.top + 250., 220., 28.);
            return inside(p, a).then_some((a, "Opacidade"));
        }
        if self.home() || self.modal() {
            return self.library_hint(p);
        }
        if self.focus {
            return None;
        }
        if self.popup != 0 {
            let b = self.pins_box();
            for i in 0..9 {
                let cell = Self::pin_cell(b, i);
                if inside(p, cell) {
                    return Some((
                        cell,
                        [
                            "Superior esquerda",
                            "Superior",
                            "Superior direita",
                            "Esquerda",
                            "Centro",
                            "Direita",
                            "Inferior esquerda",
                            "Inferior",
                            "Inferior direita",
                        ][i],
                    ));
                }
            }
            return row(
                p,
                rect(b.left, b.top, 212., 44.),
                &[
                    (42., "Borda automática"),
                    (84., "Diminuir pino"),
                    (126., ""),
                    (168., "Aumentar pino"),
                    (212., "Cor e opacidade"),
                ],
            );
        }
        if self.menu {
            let k = self.menu_factor() as f32;
            let b = self.settings_rect();
            let i = ((p.y as f32 / k - b.top) / 38.) as usize;
            if inside(p / self.menu_factor(), b) && (1..=11).contains(&i) {
                let line = rect(b.left * k, (b.top + i as f32 * 38.) * k, 230. * k, 38. * k);
                if i == 8 || i == 10 {
                    return row(
                        p,
                        line,
                        &[
                            (120. * k, ""),
                            (149. * k, "Diminuir"),
                            (195. * k, "Restaurar padrão"),
                            (230. * k, "Aumentar"),
                        ],
                    );
                }
                return Some((
                    line,
                    [
                        "",
                        "Mostrar ou ocultar a grade",
                        "Textura dos painéis",
                        "Animar os barbantes",
                        "Compartilhar atividade no Discord",
                        "Exibir o nome do quadro",
                        "Abrir arquivos .nexo neste aplicativo",
                        "Exportar o quadro em PNG",
                        "",
                        "Esmaecer pinos e cordas sob o cursor",
                        "",
                        "Mostrar dicas ao passar o mouse",
                    ][i],
                ));
            }
        }
        if self.cord_menu {
            let b = rect(80., self.sidebar() + 108., 195., 92.);
            if inside(p, b) {
                let top = p.y < b.top as f64 + 46.;
                return Some((
                    rect(b.left, if top { b.top } else { b.top + 46. }, 195., 46.),
                    if top {
                        "Criar barbante"
                    } else {
                        "Criar linha simples"
                    },
                ));
            }
        }
        if inside(
            p,
            rect(16., self.sidebar(), 54., self.step_tool() * 12. + 14.),
        ) {
            return Some((BoxF::default(), ""));
        }
        let v = self.view();
        if let Some(h) = row(
            p,
            rect(16., 15., 365., 46.),
            &[
                (47., "Voltar à biblioteca"),
                (277., "Duplo clique para renomear"),
                (320., "Desfazer · Ctrl+Z"),
                (361., "Refazer · Ctrl+Y"),
            ],
        ) {
            return Some(h);
        }
        if let Some(h) = row(
            p,
            rect(v.x as f32 - 224., v.y as f32 - 62., 205., 44.),
            &[
                (50., "Centralizar conteúdo"),
                (100., "Diminuir zoom"),
                (158., "Restaurar 100%"),
                (205., "Aumentar zoom"),
            ],
        ) {
            return Some(h);
        }
        if self.menu {
            return None;
        }
        if self.editing() && self.buttons().iter().any(|b| inside(p, *b)) {
            return Some((BoxF::default(), ""));
        }
        if let Some((b, _)) = self.vector_color_box()
            && inside(p, b)
        {
            return Some((b, "Cor dos próximos traços"));
        }
        if matches!(self.tool, Tool::Pen | Tool::Marker) {
            return row(
                p,
                self.pen_box(),
                &[
                    (62., "Cor do traço"),
                    (96., "Diminuir espessura"),
                    (126., ""),
                    (168., "Aumentar espessura"),
                ],
            );
        }
        if let Some(b) = self.unlock_box()
            && inside(p, b)
        {
            return Some((b, "Desbloquear"));
        }
        if let Some((b, _)) = self.note_bar()
            && inside(p, b)
        {
            return row(
                p,
                b,
                &[(48., "Alternar nota e folha"), (96., "Cor do papel")],
            );
        }
        if let Some((b, _)) = self.vector_bar()
            && inside(p, b)
        {
            return row(
                p,
                b,
                &[
                    (30., "Alternar ponta esquerda"),
                    (71., "Alternar tracejado"),
                    (101., "Alternar ponta direita"),
                    (136., "Diminuir espessura"),
                    (172., ""),
                    (207., "Aumentar espessura"),

                    (b.right-b.left-55., "Endireitar linha"),
                    (400., "Cor da linha"),
                ],
            );
        }
        if let Some((b, _, size, cord, loose)) = self.bar() {
            if !cord && !loose && size == 0. {
                return row(p,b,&[(48., "Adicionar pino")]);
            }
            let fim = b.right-b.left;
            return row(p,b,&[
                (44., if cord || loose { "" } else { "Desativar pino" }),
                (84., "Diminuir tamanho"), (124., ""), (164., "Aumentar tamanho"),
                (if cord {204.} else {164.}, "Alternar tipo de corda"),
                (fim-44., "Endireitar corda"), (fim, "Cor e opacidade"),
            ]);
        }
        None
    }
    pub(super) fn draw_feedback(&self) {
        if let Some((b, label)) = self.hint_at(self.cursor)
            && !label.is_empty()
        {
            // Biblioteca, menus e grade já desenham sua própria resposta visual.
            if !self.home() && !self.modal() && !self.menu && !self.cord_menu && self.popup == 0 {
                self.graphics.hover_round(b);
            }
            if self.settings.tips && self.tip.visible {
                self.draw_hint(label, b, b.bottom + 6.)
            }
        }
    }
}
