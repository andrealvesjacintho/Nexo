//! Controles locais de backup na biblioteca.
use super::*;
use std::sync::atomic::Ordering::Relaxed;
use storage::backup::{Action, Choice};
// Reserva espaço para os nomes das três ações em cada linha.
fn backup_button(r: BoxF, n: usize) -> BoxF {
    let width = (r.right - r.left - 28.) / 2.;
    rect(r.left + 10. + n as f32 * (width + 8.), r.top + 8., width, 36.)
}
// Os mesmos retângulos orientam o desenho e a resposta ao clique.
fn conflict_button(r: BoxF, n: usize) -> BoxF {
    rect(r.left + 16. + n as f32 * 78., r.top + 80., 70., 38.)
}
fn page_button(r: BoxF, next: bool) -> BoxF {
    rect(if next { r.right - 60. } else { r.left + 10. }, r.bottom - 40., 50., 32.)
}
fn action_box(r: BoxF, top: f32, n: usize) -> BoxF {
    rect(r.right - 130. + n as f32 * 38., top, 34., 32.)
}
impl App {
    // Pagina sem cobrir o botão de nuvem. Desenho e cliques usam a mesma geometria.
    pub(super) fn copy_panel(&self) -> (BoxF, usize) {
        let v = self.view();
        let count = self.library.automatic.len();
        let rows = (((v.y - 188.) / 66.) as usize).clamp(1, 4);
        let shown = count.max(1).min(rows);
        let w = 340f32.min(v.x as f32 - 16.);
        (
            rect(
                if self.settings.fechar_direita {self.botao_inicio(3).left.min(v.x as f32-w-8.)} else {(v.x as f32 - w - 50.).max(8.)},
                81.,
                w,
                if self.library.confirm_copy.is_some() {
                    196.
                } else {
                    62. + shown as f32 * 66. + if count > rows { 40. } else { 0. }
                },
            ),
            rows,
        )
    }
    // A operação com arquivos roda fora da janela, após a decisão do usuário.
    fn act_copy(&mut self, index: usize, action: Action) {
        let l = &mut self.library;
        let Some(c) = l.automatic.get(index).cloned() else {
            return;
        };
        let folder = l.folder.clone();
        self.message = None;
        l.confirm_copy = None;
        l.backup_menu = false;
        l.reopen_copies = action == Action::Delete;
        l.job = Some(media::spawn(move || {
            storage::backup::restore(&folder, &c, action)?;
            Ok(Done::Refresh)
        }));
    }
    // A confirmação fica separada da ação inicial para evitar a aceitação por clique duplo.
    fn click_copies(&mut self, p: Point) {
        let (r, rows) = self.copy_panel();
        let x = r.left;
        let y = r.top;
        if !inside(p, r) {
            self.library.backup_menu = false;
            self.library.confirm_copy = None;
            return;
        }
        if let Some((idx, action)) = self.library.confirm_copy {
            if inside(p, rect(x + 18., y + 146., 130., 38.)) {
                self.library.confirm_copy = None;
            } else if inside(p, rect(r.right - 161., y + 146., 143., 38.)) {
                self.act_copy(idx, action);
            }
            return;
        }
        for n in 0..2 {
            if inside(p, backup_button(r, n)) {
                self.library.backup_menu = false;
                self.library.backup_pick = Some(n == 0);
                return;
            }
        }
        let l = &mut self.library;
        // Recalcula a página ao redimensionar a janela.
        l.page = l.page.min(l.automatic.len().saturating_sub(1) / rows);
        let start = l.page * rows;
        for j in 0..rows.min(l.automatic.len().saturating_sub(start)) {
            let top = y + 56. + j as f32 * 66.;
            for (n, action) in [Action::New, Action::Replace, Action::Delete]
                .into_iter()
                .enumerate()
            {
                if inside(p, action_box(r, top + 13., n)) {
                    if action == Action::New {
                        self.act_copy(start + j, action);
                    } else {
                        self.library.confirm_copy = Some((start + j, action));
                    }
                    return;
                }
            }
        }
        if l.automatic.len() > rows && p.y >= r.bottom as f64 - 40. {
            if inside(p, page_button(r, false)) {
                l.page = l.page.saturating_sub(1);
            } else if inside(p, page_button(r, true)) && start + rows < l.automatic.len() {
                l.page += 1;
            }
        }
    }
    // Lista apenas nomes e metadados. Nenhuma miniatura é solicitada para as cópias.
    fn draw_copies(&self) {
        let (r, rows) = self.copy_panel();
        let x = r.left;
        let y = r.top;
        let w = r.right - x;
        let l = &self.library;
        let page = l.page.min(l.automatic.len().saturating_sub(1) / rows);
        let g = &self.graphics;
        let label = |s: &str, b: BoxF, style, c| self.theme.text(g, s, b, style, c);
        let _anim=self.expandir(abertura::Painel::Copias,r);
        g.panel(r, self.settings.grain);
        if let Some((idx, action)) = l.confirm_copy {
            let c = &l.automatic[idx];
            let del = action == Action::Delete;
            label(
                if del {
                    "Excluir esta cópia?"
                } else {
                    "Substituir o quadro original?"
                },
                rect(x + 18., y + 14., w - 36., 36.),
                1,
                0xffffff,
            );
            label(
                if del { &c.board } else { &c.board },
                rect(x + 18., y + 51., w - 36., 32.),
                0,
                0xffffff,
            );
            label(
                if del {
                    "A exclusão é permanente."
                } else {
                    "O quadro atual será salvo em outra cópia."
                },
                rect(x + 18., y + 86., w - 36., 40.),
                0,
                0xcdcdcd,
            );
            for (caixa,id) in [(rect(x+18.,y+146.,130.,38.),20),(rect(r.right-161.,y+146.,143.,38.),22)] {
                if inside(self.cursor,caixa) {g.hover_round(caixa);}
                g.icon((caixa.left+caixa.right)*0.5,y+165.,id,0xffffff);
            }
            return;
        }
        let mut tip = None;
        let mut icon = |row: BoxF, id: usize, msg: &'static str| {
            let hover = inside(self.cursor, row);
            if hover {
                tip = Some((msg, row));
            }
            g.round(row, 6., if hover { 0x363636 } else { 0x212121 }, 0);
            g.icon(
                (row.left + row.right) / 2.,
                (row.top + row.bottom) / 2.,
                id,
                0xffffff,
            );
        };
        for (n, title) in ["Exportar backup", "Importar backup"]
            .into_iter()
            .enumerate()
        {
            icon(
                backup_button(r, n),
                16 + n,
                title,
            );
        }
        g.fill(rect(x + 16., y + 49., w - 32., 1.), rgb(g.ui(0x262626)));
        if l.automatic.is_empty() {
            label(
                "Nenhum backup feito.",
                rect(x + 18., y + 50., w - 36., r.bottom-y-50.),
                6,
                0xaaaaaa,
            );
        }
        for (j, c) in l.automatic.iter().skip(page * rows).take(rows).enumerate() {
            let top = y + 56. + j as f32 * 66.;
            g.round(rect(x + 10., top, w - 20., 58.), 8., 0x191919, 0x282828);
            label(&name(std::path::Path::new(&c.board)), rect(x + 20., top + 4., w - 153., 26.), 1, 0xeeeeee);
            label(&c.details, rect(x + 20., top + 29., w - 153., 22.), 4, 0xbebebe);
            for (n, title) in ["Importar como novo", "Substituir original", "Excluir cópia"]
                .into_iter()
                .enumerate()
            {
                icon(action_box(r, top + 13., n), 18 + n, title);
            }
        }
        if self.tip.visible
            && let Some((msg, row)) = tip
        {
            self.draw_hint(msg, row, row.top - 40.);
        }
        if l.automatic.len() > rows {
            let pages = l.automatic.len().div_ceil(rows);
            for next in [false, true] {
                let button = page_button(r, next);
                let enabled = if next { page + 1 < pages } else { page > 0 };
                let hover = enabled && inside(self.cursor, button);
                g.round(button, 6., if hover { 0x383838 } else { 0x202020 }, 0);
                let center = Point::new((button.left + 25.) as _, (button.top + 16.) as _);
                g.oriented(Frame::new(center, Point::default(), if next { 180. } else { 0. }), || {
                    g.chalk_alpha(center.x as _, center.y as _, 4, 0xffffff, if enabled { 1. } else { 0.25 });
                });
            }
            label(&format!("{} / {}", page + 1, pages),
                rect(x + w / 2. - 22., r.bottom - 40., 82., 34.), 0, 0xbbbbbb);
        }
    }

    // Calcula a janela central compartilhada por progresso e decisões.
    fn backup_box(&self) -> BoxF {
        let v = self.view();
        if self.library.backup_import.is_some() && self.library.backup_progress.is_none() {
            return rect((v.x as f32 - 336.) / 2., (v.y as f32 - 134.) / 2., 336., 134.);
        }
        rect(
            (v.x as f32 - 410.) / 2.,
            (v.y as f32 - 240.) / 2.,
            410.,
            240.,
        )
    }
    // Trata clique na nuvem, menu, cancelar e decisões explícitas de colisão.
    pub(super) fn backup_click(&mut self, p: Point) -> bool {
        let boxr = self.backup_box();
        if let Some(progress) = &self.library.backup_progress {
            if inside(p, rect(boxr.left + 281., boxr.top + 184., 112., 38.)) {
                progress.cancel.store(true, Relaxed);
            }
            return true;
        }
        if self.library.backup_import.is_some() {
            if let Some((_, choice)) = [Choice::Keep, Choice::Replace, Choice::Both, Choice::Skip]
                .into_iter().enumerate().find(|(n, _)| inside(p, conflict_button(boxr, *n)))
            {
                let import = self.library.backup_import.take().unwrap();
                self.continue_backup(import, Some(choice));
            } else if inside(p, rect(boxr.right - 44., boxr.top + 6., 38., 32.)) {
                self.cancelar_importacao();
            }
            return true;
        }
        if self.busy() || self.library.dialog.is_some() {
            return false;
        }
        if self.library.backup_menu {
            self.click_copies(p);
            return true;
        }
        if inside(p, self.botao_inicio(2)) {
            self.library.menu = None;
            self.library.page = 0;
            self.library.confirm_copy = None;
            match storage::backup::copies(&self.library.folder) {
                Ok(list) => {
                    self.library.automatic = list;
                    self.library.backup_menu = true;
                }
                Err(e) => self.error(e),
            }
            return true;
        }
        false
    }
    // Desenha o ícone de nuvem, dica, menu e progresso da tarefa local.
    pub(super) fn backup_draw(&self) {
        let g = &self.graphics;
        let t = &self.theme;
        let v = self.view().x as f32;
        let r = self.botao_inicio(2);
        let hover = !self.modal() && !self.busy() && !self.library.configurando && inside(self.cursor, r);
        g.round_raw(r,8.,if g.claro.get(){if hover {0xdadada}else{0xeeeeee}}else if hover {0x343434}else{0x181818},if g.claro.get(){0xbdbdbd}else{0x363636});
        let x = r.left + 22.;
        let y = r.top + 22.;
        g.icon(x, y, 11, 0xe8e8e8);
        if self.library.backup_menu {
            self.draw_copies();
        } else if hover {
            self.draw_hint("Backup local", r, 81.);
        }
        let r = self.backup_box();
        if let Some(p) = &self.library.backup_progress {
            let _anim=self.expandir(abertura::Painel::Backup,r);
            g.fill(
                rect(0., 0., v, self.view().y as f32),
                color(0., 0., 0., 0.68),
            );
            g.panel(r, self.settings.grain);
            t.text(
                g,
                "Backup local",
                rect(r.left + 20., r.top + 15., 370., 36.),
                2,
                0xffffff,
            );
            let done = p.done.load(Relaxed);
            let total = p.total.load(Relaxed);
            let fraction = if total > 0 {
                done as f32 / total as f32
            } else {
                0.
            };
            t.text(
                g,
                &format!("Verificando e copiando  {done} / {total}"),
                rect(r.left + 20., r.top + 72., 370., 36.),
                1,
                0xffffff,
            );
            g.round(rect(r.left + 20., r.top + 116., 370., 8.), 4., 0x363636, 0);
            if fraction > 0. {
                g.round(
                    rect(r.left + 20., r.top + 116., 370. * fraction, 8.),
                    4.,
                    0xf2f2f2,
                    0,
                );
            }
            g.round(
                rect(r.left + 281., r.top + 184., 112., 38.),
                7.,
                0x343434,
                0,
            );
            g.icon(
                r.left + 337.,
                r.top + 203.,
                20,
                if p.cancel.load(Relaxed) {
                    0x909090
                } else {
                    0xffffff
                },
            );
        }
        if let Some(i) = &self.library.backup_import
            && let Some((name, _)) = i.current(&self.library.folder)
        {
            let _anim=self.expandir(abertura::Painel::Backup,r);
            g.fill(
                rect(0., 0., v, self.view().y as f32),
                color(0., 0., 0., 0.68),
            );
            g.panel(r, self.settings.grain);
            t.text(
                g,
                "Quadro já existente",
                rect(r.left + 16., r.top + 10., 278., 33.),
                2,
                0xffffff,
            );
            g.icon(r.right - 18., r.top + 22., 20, 0xf5f5f5);
            t.text(
                g,
                &name,
                rect(r.left + 16., r.top + 42., 304., 32.),
                1,
                0xd0d0d0,
            );
            for (n, (id, label)) in [
                (17, "Manter o local"),
                (27, "Substituir e guardar cópia local"),
                (19, "Manter ambos"),
                (16, "Ignorar este quadro"),
            ].into_iter().enumerate() {
                let button = conflict_button(r, n);
                let hover = inside(self.cursor, button);
                g.round(button, 6., if hover { 0x404040 } else { 0x222222 }, 0);
                g.chalk(button.left + 35., button.top + 19., id, 0xffffff);
                if hover {
                    self.draw_hint(label, button, r.bottom + 5.);
                }
            }
        }
    }
}

impl App {
    pub(super) fn backup_hint(&self,p:Point)->Option<(BoxF,&'static str)> {
        let r=self.backup_box();
        if self.library.backup_import.is_some() {
            return (0..4).map(|i|(conflict_button(r,i),"")).find(|(b,_)|inside(p,*b))
        }
        if self.cloud_open() {
            let (r,rows)=self.copy_panel();
            let l=&self.library;
            if l.confirm_copy.is_some() {
                return [(rect(r.left+18.,r.top+146.,130.,38.),"Cancelar"),(rect(r.right-161.,r.top+146.,143.,38.),"Confirmar")].into_iter().find(|(b,_)|inside(p,*b))
            }
            for i in 0..2 {
                let b=backup_button(r,i);
                if inside(p,b) {return Some((b,""))}
                let b=page_button(r,i==1);
                if l.automatic.len()>rows && inside(p,b) {return Some((b,if i==1 {"Próxima página"}else{"Página anterior"}))}
            }
            for j in 0..rows.min(l.automatic.len().saturating_sub(l.page*rows)) {
                for i in 0..3 {
                    let b=action_box(r,r.top+69.+j as f32*66.,i);
                    if inside(p,b) {return Some((b,""))}
                }
            }
            return None
        }
        let r=self.botao_inicio(2);
        inside(p,r).then_some((r,""))
    }
}
