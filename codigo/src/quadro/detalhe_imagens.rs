// Texturas transitórias. A fila e as chaves pertencem a um quadro, nunca ao arquivo.
use super::*;
use crate::media::{self, Pixels};
use std::{
    cell::RefCell,
    sync::mpsc::{Receiver, TryRecvError},
};
type Key = (Id, u32);
type Pending = (Key, Receiver<Result<Pixels>>);
#[derive(Default)]
pub(super) struct Levels {
    wanted: RefCell<BTreeSet<Key>>,
    cache: HashMap<Key, Option<ID2D1Bitmap1>>,
    order: Vec<Key>,
    job: Option<Pending>,
}
impl Levels {
    pub fn begin(&self) {
        self.wanted.borrow_mut().clear()
    }
    pub fn pending(&self) -> bool {
        self.job.is_some()
    }
    pub fn choose<'a>(&'a self, i: &Image, s: Point, source: &'a ID2D1Bitmap1) -> &'a ID2D1Bitmap1 {
        self.selecionar(i,s,source,true)
    }
    // Durante o zoom só reutiliza níveis prontos. A fila é consumida após a animação.
    pub fn durante_zoom<'a>(&'a self, i: &Image, s: Point, source: &'a ID2D1Bitmap1) -> &'a ID2D1Bitmap1 {
        if self.cache.is_empty() { return source; }
        self.selecionar(i,s,source,false)
    }
    fn selecionar<'a>(&'a self, i: &Image, s: Point, source: &'a ID2D1Bitmap1, solicitar: bool) -> &'a ID2D1Bitmap1 {
        let region = i.crop.map_or(Point::new(1., 1.), |c| c.b - c.a);
        let needed = (s.x / region.x).max(s.y / region.y);
        let Some(side) = [128u32, 256, 512, 1024, 2048]
            .into_iter()
            .find(|&k| needed <= k as f64)
        else {
            return source;
        };
        let key = (i.asset, side);
        if solicitar {
            let original = unsafe { source.GetPixelSize() };
            if side * 3 > original.width.max(original.height) * 2 { return source; }
            self.wanted.borrow_mut().insert(key);
        }
        // Na aproximação nunca esticar uma miniatura insuficiente.
        self.cache
            .get(&key)
            .and_then(Option::as_ref)
            .unwrap_or(source)
    }
    pub fn request(&mut self, assets: &Assets) {
        if self.pending() {
            return;
        }
        let visible = self.wanted.get_mut();
        for &key in visible.iter() {
            if self.cache.contains_key(&key) {
                continue;
            }
            let Some(bytes) = assets.get(&key.0).cloned() else {
                continue;
            };
            // No máximo 64 MiB (estimativa conservadora para texturas quadradas).
            // Se todas as entradas estiverem visíveis, não entrar em ciclo de expulsão.
            while self.order.len() >= 256
                || self.order.iter().map(|k| k.1 * k.1).sum::<u32>() + key.1 * key.1
                    > 16 * 1024 * 1024
            {
                let Some(n) = self.order.iter().position(|k| !visible.contains(k)) else {
                    return;
                };
                self.cache.remove(&self.order.remove(n));
            }
            self.job = Some((key, media::spawn(move || media::decode(&bytes, key.1))));
            break;
        }
    }
    pub fn poll(&mut self, g: &Graphics) -> bool {
        let Some((key, rx)) = &self.job else {
            return false;
        };
        let pic = match rx.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(Ok(p)) => g.upload(&p).ok(),
            _ => None,
        };
        self.cache.insert(*key, pic);
        self.order.push(*key);
        self.job = None;
        true
    }
}
