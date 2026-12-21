//! Controles locais de backup na biblioteca.
use super::*;
use std::sync::atomic::Ordering::Relaxed;
use storage::backup::{Action, Choice};
// Reserva espaço para os nomes das três ações em cada linha.
fn action_box(r: BoxF, top: f32, n: usize) -> BoxF {
    rect(r.right - 124. + n as f32 * 38., top, 34., 32.)
}
impl App {
    // Pagina sem cobrir o botão de nuvem. Desenho e cliques usam a mesma geometria.
    fn copy_panel(&self) -> (BoxF, usize) {
        let v = self.view();
        let count = self.library.automatic.len();
        let rows = (((v.y - 201.) / 38.) as usize).clamp(1, 10);
        let shown = count.max(1).min(rows);
        let w = 340f32.min(v.x as f32 - 16.);
        (
            rect(
                (v.x as f32 - w - 50.).max(8.),
                81.,
                w,
                if self.library.confirm_copy.is_some() {
                    196.
                } else {
                    62. + shown as f32 * 38. + if count > rows { 40. } else { 0. }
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
        l.confirm_copy = None;
        l.backup_menu = false;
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
            if inside(p, rect(x + 10. + n as f32 * 46., y + 8., 40., 36.)) {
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
            let top = y + 56. + j as f32 * 38.;
            for (n, action) in [Action::New, Action::Replace, Action::Delete]
                .into_iter()
                .enumerate()
            {
                if inside(p, action_box(r, top, n)) {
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
            if p.x < (x + 110.) as f64 {
                l.page = l.page.saturating_sub(1);
            } else if p.x > (r.right - 110.) as f64 && start + rows < l.automatic.len() {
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
            g.icon(x + 83., y + 165., 20, 0xf5f5f5);
            g.icon(r.right - 90., y + 165., 22, 0xff5757);
            return;
        }
        let mut tip = None;
        let mut icon = |row: BoxF, id: usize, msg: &'static str| {
            let hover = inside(self.cursor, row);
            if hover {
                tip = Some(msg);
            }
            g.round(row, 6., if hover { 0x363636 } else { 0x212121 }, 0);
            g.icon(
                (row.left + row.right) / 2.,
                (row.top + row.bottom) / 2.,
                id,
                if id == 20 && hover {
                    0xff5757
                } else {
                    0xf5f5f5
                },
            );
        };
        for (n, title) in ["Exportar backup", "Importar backup"]
            .into_iter()
            .enumerate()
        {
            icon(
                rect(x + 10. + n as f32 * 46., y + 8., 40., 36.),
                16 + n,
                title,
            );
        }
        g.fill(rect(x + 16., y + 49., w - 32., 1.), rgb(0x363636));
        if l.automatic.is_empty() {
            label(
                "Nenhuma cópia automática.",
                rect(x + 18., y + 55., w - 36., 36.),
                0,
                0xaaaaaa,
            );
        }
        for (j, c) in l.automatic.iter().skip(page * rows).take(rows).enumerate() {
            let top = y + 56. + j as f32 * 38.;
            label(&c.details, rect(x + 14., top, w - 144., 32.), 0, 0xeeeeee);
            for (n, title) in ["Como novo", "Substituir original", "Excluir cópia"]
                .into_iter()
                .enumerate()
            {
                icon(action_box(r, top, n), 18 + n, title);
            }
        }
        if self.tip.visible
            && let Some(msg) = tip
        {
            let w = (msg.chars().count() as f32 * 7.5 + 24.).min(self.view().x as f32 - 10.);
            let tx = (self.cursor.x as f32 + 10.).min(self.view().x as f32 - w - 5.);
            let ty = (self.cursor.y as f32 - 47.).max(5.);
            g.panel(rect(tx, ty, w, 34.), false);
            label(msg, rect(tx + 10., ty, w - 16., 34.), 0, 0xffffff);
        }
        if l.automatic.len() > rows {
            let pages = l.automatic.len().div_ceil(rows);
            if page > 0 {
                label(
                    "‹ Anterior",
                    rect(x + 18., r.bottom - 40., 92., 34.),
                    0,
                    0xffffff,
                );
            }
            label(
                &format!("{} / {}", page + 1, pages),
                rect(x + w / 2. - 22., r.bottom - 40., 82., 34.),
                0,
                0xbbbbbb,
            );
            if page + 1 < pages {
                label(
                    "Próxima ›",
                    rect(r.right - 88., r.bottom - 40., 82., 34.),
                    0,
                    0xffffff,
                );
            }
        }
    }

    // Calcula a janela central compartilhada por progresso e decisões.
    fn backup_box(&self) -> BoxF {
        let v = self.view();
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
        let v = self.view().x as f32;
        if let Some(progress) = &self.library.backup_progress {
            if inside(p, rect(boxr.left + 281., boxr.top + 184., 112., 38.)) {
                progress.cancel.store(true, Relaxed);
            }
            return true;
        }
        if self.library.backup_import.is_some() {
            if inside(p, rect(boxr.left + 20., boxr.top + 92., 370., 124.)) {
                let row = ((p.y - boxr.top as f64 - 92.) / 31.) as usize;
                if let Some(&choice) =
                    [Choice::Keep, Choice::Replace, Choice::Both, Choice::Skip].get(row)
                {
                    let import = self.library.backup_import.take().unwrap();
                    self.continue_backup(import, Some(choice));
                }
            } else if inside(p, rect(boxr.right - 44., boxr.top + 6., 38., 32.)) {
                self.library.backup_import = None;
                self.refresh();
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
        if inside(p, rect(v - 150., 28., 44., 44.)) {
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
        let r = rect(v - 150., 28., 44., 44.);
        let hover = inside(self.cursor, r);
        g.round(r, 8., if hover { 0x343434 } else { 0x181818 }, 0x363636);
        let x = r.left + 22.;
        let y = r.top + 22.;
        g.icon(x, y, 11, 0xe8e8e8);
        if self.library.backup_menu {
            self.draw_copies();
        } else if hover {
            g.panel(rect(v - 172., 81., 104., 30.), false);
            t.text(
                g,
                "Backup local",
                rect(v - 162., 81., 94., 30.),
                0,
                0xffffff,
            );
        }
        let r = self.backup_box();
        if let Some(p) = &self.library.backup_progress {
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
            g.fill(
                rect(0., 0., v, self.view().y as f32),
                color(0., 0., 0., 0.68),
            );
            g.panel(r, self.settings.grain);
            t.text(
                g,
                "Quadro já existente",
                rect(r.left + 20., r.top + 10., 350., 33.),
                2,
                0xffffff,
            );
            g.icon(r.right - 18., r.top + 22., 20, 0xf5f5f5);
            t.text(
                g,
                &name,
                rect(r.left + 20., r.top + 49., 370., 32.),
                1,
                0xd0d0d0,
            );
            for (n, label) in [
                "Manter o local",
                "Substituir (guardar cópia local)",
                "Manter ambos",
                "Ignorar",
            ]
            .iter()
            .enumerate()
            {
                let row = rect(r.left + 20., r.top + 92. + n as f32 * 31., 370., 30.);
                g.round(
                    row,
                    5.,
                    if inside(self.cursor, row) {
                        0x474747
                    } else {
                        0x202020
                    },
                    0,
                );
                t.text(
                    g,
                    label,
                    rect(row.left + 10., row.top, 350., 30.),
                    0,
                    0xffffff,
                );
            }
        }
    }
}
