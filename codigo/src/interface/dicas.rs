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
// Mesma margem até a borda e o separador, mantendo a área clicável inteira.
fn margem_conexao((area, rotulo): (BoxF, &'static str)) -> (BoxF, &'static str) {
    (rect(area.left+2., area.top+2., (area.right-area.left-4.).max(1.), area.bottom-area.top-4.), rotulo)
}
impl App {
    pub(super) fn dica_config(&self, p:Point) -> Hint {
        if self.ponteiro.aberto {return None}
        let k=self.menu_factor() as f32;
        let local=p/self.menu_factor();
        let r=self.settings_rect();
        let b=Self::botao_feedback(r,self.menu_scroll);
        if inside(local,r) && inside(local,b) {
            return Some((rect(b.left*k,b.top*k,300.*k,36.*k),"Enviar feedback"));
        }
        // O título continua clicável, mas a seta já indica o estado da categoria.
        for n in [1, 8, 12] {
            if !inside(local,r) || local.y >= self.fim_opcoes(r) as f64 {break}
            let y=r.top+6.+36.*self.linha_menu(n)? as f32-self.menu_scroll;
            if inside(local, rect(r.left, y, 316., 36.)) {
                return Some((rect(r.left*k, y*k, 316.*k, 36.*k), ""));
            }
        }
        let i=self.opcao_em(local)?;
        if i==6 && self.board().images.is_empty(){return None}
        let y=if i==6 {r.bottom-78.} else {r.top+6.+self.linha_menu(Self::OPCOES[i])? as f32*36.-self.menu_scroll};
        if i==0 {
            for n in 0..=self.settings.grid as usize {
                let a=self.amostra_quadro(n);
                if inside(local,a) {return Some((rect(a.left*k,a.top*k,32.*k,32.*k),if n==0 {"Cor do fundo"}else{"Cor da grade"}))}
            }
            return row(p,rect(254.*k,y*k,126.*k,36.*k),&[(42.*k,"Desligado"),(84.*k,"Pontilhado"),(126.*k,"Grade")]);
        }
        if i==13 && self.settings.cursor_personalizado && (290.0..332.0).contains(&local.x) {
            return Some((rect(290.*k,y*k,42.*k,36.*k),"Personalizar cursor"));
        }
        if i==3 && (290.0..332.0).contains(&local.x) {
            return Some((rect(290.*k,y*k,42.*k,36.*k),"Adicionar ou reenviar atividade no Discord"));
        }
        if i==9 && !self.settings.fade || i==4 && !self.settings.discord || i==12 && !(self.settings.tips && self.settings.animacoes) {return None}
        if i==7 || i==9 {
            return row(p,rect(272.*k,y*k,108.*k,36.*k),&[(30.*k,"Diminuir"),(78.*k,"Restaurar padrão"),(108.*k,"Aumentar")]);
        }
        if i==2 && self.config_inicio() {
            return Some((rect(88.*k,y*k,300.*k,36.*k),"Trocar o lado do botão de fechar"));
        }
        return Some((rect(88.*k,y*k,300.*k,36.*k),["","Textura dos painéis","Animar os barbantes","Compartilhar atividade no Discord","Exibir o nome do quadro","Abrir arquivos .nexo neste aplicativo","Exportar o quadro em PNG","","Esmaecer pinos e cordas sob o cursor","","Mostrar dicas ao passar o mouse","Alternar tema claro e escuro","Mostrar demonstrações nas ferramentas","Usar cursor personalizado no quadro","Animar menus e transições"][i]));
    }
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
            let x = q.fechar();
            if inside(p, x) {
                return Some((x, "Cancelar alteração"));
            }
            let a = rect(b.left + 12., b.top + 249., 212., 28.);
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
            for i in (0..9).filter(|_|self.popup==2 || self.encaixando()) {
                let cell = self.pin_cell(b, i);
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
        if self.menu { return self.dica_config(p); }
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
        let (undo,redo)=self.editor.history_available();
        if let Some(h) = row(
            p,
            rect(16., 15., 365., 46.),
            &[
                (47., "Voltar à biblioteca"),
                (55., ""),
                (277., "Duplo clique para renomear"),
                (320., if undo {"Desfazer · Ctrl+Z"}else{""}),
                (361., if redo {"Refazer · Ctrl+Y"}else{""}),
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
        if let Some(dica)=self.dica_coletiva(p){return Some(dica);}
        if let Some((b, _)) = self.note_bar()
            && inside(p, b)
        {
            if let Some(Selection::Image(id))=self.selection && self.board().image(id)?.asset!=0 {
                return row(p,b,&[(48.,"Alternar Polaroid"),(96.,"Cor da moldura")])
            }
            return row(
                p,
                b,
                &[(48., "Alternar nota e folha"), (96., "Cor do papel")],
            );
        }
        if let Some((b, _)) = self.vector_bar()
            && inside(p, b)
        {
            // Centraliza a caixa sobre o desenho de cada ponta, mantendo a área de clique.
            let x = p.x - b.left as f64;
            if x < 30. || (71.0..101.0).contains(&x) {
                let (centro, dica) = if x < 30. {
                    (21., "Alternar ponta esquerda")
                } else {
                    (79., "Alternar ponta direita")
                };
                return Some((rect(b.left + centro - 13., b.top + 5., 26., 28.), dica));
            }
            return row(
                p,
                b,
                &[
                    (30., ""),
                    (71., "Alternar tracejado"),
                    (101., ""),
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
                return row(p,b,&[(44., "Adicionar pino")]).map(margem_conexao);
            }
            let fim = b.right-b.left;
            return row(p,b,&[
                (44., if cord { "Cortar corda" } else if loose { "" } else { "Desativar pino" }),
                (84., "Diminuir tamanho"), (124., ""), (164., "Aumentar tamanho"),
                (if cord {204.} else {164.}, "Alternar tipo de corda"),
                (fim-44., "Endireitar corda"), (fim, "Cor e opacidade"),
            ]).map(margem_conexao);
        }
        None
    }
    pub(super) fn draw_feedback(&self) {
        if let Some((b, label)) = self.hint_at(self.cursor)
            && !label.is_empty()
        {
            // Biblioteca, menus e grade já desenham sua própria resposta visual.
            if !self.home() && !self.modal() && !self.menu && !self.cord_menu && self.popup == 0 && self.dica_coletiva(self.cursor).is_none() {
                self.graphics.hover_round(b);
            }
            if self.settings.tips && self.tip.visible {
                self.draw_hint(label, b, b.bottom + 6.)
            }
        }
    }
}
