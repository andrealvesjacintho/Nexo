//! A seleção compartilha mídia imutável até a serialização.
use crate::{
    camera::Point,
    model::{Board, Id},
    storage::Assets,
};
use anyhow::{Context, Result, ensure};
use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
};

const V15_MAGIC: &[u8] = b"NEXO\0SEL\x0b";
const V13_MAGIC: &[u8] = b"NEXO\0SEL\x0a";
const V12_MAGIC: &[u8] = b"NEXO\0SEL\x09";
const V10_MAGIC: &[u8] = b"NEXO\0SEL\x08";
const V9_MAGIC: &[u8] = b"NEXO\0SEL\x07";
const V8_MAGIC: &[u8] = b"NEXO\0SEL\x06";
const V6_MAGIC: &[u8] = b"NEXO\0SEL\x05";
const V5_MAGIC: &[u8] = b"NEXO\0SEL\x04";
const NOTE_MAGIC: &[u8] = b"NEXO\0SEL\x03";
const RICH_MAGIC: &[u8] = b"NEXO\0SEL\x02";
const MAGIC: &[u8] = b"NEXO\0SEL\x01";

pub struct Fragment {
    pub board: Board,
    pub assets: Assets,
}

// Lista recursos necessários sem repetições.
fn media_ids(board: &Board) -> BTreeSet<Id> {
    board
        .images
        .iter()
        .map(|i| i.asset)
        .filter(|&id| id != 0)
        .collect()
}
// Separa bytes usando o tamanho declarado.
fn read_chunk<'a>(bytes: &mut &'a [u8]) -> Result<&'a [u8]> {
    let (len, tail) = bytes.split_at_checked(8).context("Seleção incompleta")?;
    let n = usize::try_from(u64::from_le_bytes(len.try_into()?))?;
    let (data, rest) = tail.split_at_checked(n).context("Mídia incompleta")?;
    *bytes = rest;
    Ok(data)
}

impl Fragment {
    // Recorta a seleção e as cordas internas para transferência.
    pub fn capture(board: &Board, ids: &BTreeSet<Id>, media: &Assets) -> Result<Self> {
        let pontas = board.pontas(ids);
        let mut snapshot = Board {
            next_id: board.next_id,
            images: board
                .images
                .iter()
                .filter(|i| ids.contains(&i.id))
                .cloned()
                .collect(),
            dormant: board.dormant.iter().filter(|c| pontas.contains(&c.from) && pontas.contains(&c.to)).cloned().collect(),
            cords: board
                .cords
                .iter()
                .filter(|c| pontas.contains(&c.from) && pontas.contains(&c.to))
                .cloned()
                .collect(),
            ..Board::default()
        };
        snapshot.clean_groups();
        snapshot.follow_corners();
        ensure!(
            !snapshot.images.is_empty() && snapshot.images.len() == ids.len(),
            "Selecione um ou mais elementos."
        );
        let mut assets = Assets::new();
        for id in media_ids(&snapshot) {
            assets.insert(
                id,
                media
                    .get(&id)
                    .context("Mídia indisponível para cópia")?
                    .clone(),
            );
        }
        Ok(Self {
            board: snapshot,
            assets,
        })
    }
    // Obtém o canto de referência da seleção.
    pub fn origin(&self) -> Point {
        self.board
            .images
            .iter()
            .fold(Point::new(f64::MAX, f64::MAX), |p, i| {
                Point::new(p.x.min(i.position.x), p.y.min(i.position.y))
            })
    }
    // Os comprimentos distinguem dados binários do preenchimento HGLOBAL.
    // Serializa elementos e mídias com comprimentos explícitos.
    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut bytes = if self.board.images.iter().any(|i| !i.pinos_extras.is_empty()) {
            V15_MAGIC
        } else if self.board.images.iter().any(|i|i.polaroid() || i.legenda_oculta.is_some()){V13_MAGIC} else if !self.board.dormant.is_empty() || self.board.images.iter().any(|i|i.inactive_pin.is_some()) {
            V12_MAGIC
        } else if self.board.images.iter().any(|i|
            i.shape.is_some_and(|f| f.linked() || f.bend.is_some()) ||
            i.text.as_ref().is_some_and(|t| t.other_background.is_some())) {
            V10_MAGIC
        } else if self
            .board
            .images
            .iter()
            .any(|i| i.group_angle != 0. || !i.inner.is_empty())
        {
            V9_MAGIC
        } else if self
            .board
            .images
            .iter()
            .any(|i| i.crop.is_some() || i.drawing.is_some() || i.shape.is_some())
        {
            V8_MAGIC
        } else if self.board.images.iter().any(|i| i.group != 0 || i.locked) {
            V6_MAGIC
        } else if self
            .board
            .images
            .iter()
            .any(|i| i.shape.is_some() || i.text.as_ref().is_some_and(|t| t.note == 3))
        {
            V5_MAGIC
        } else if self.board.images.iter().any(|i| {
            i.text
                .as_ref()
                .is_some_and(|t| t.auto_size != 0 || t.note != 0)
        }) {
            NOTE_MAGIC
        } else if self.board.images.iter().any(|i| i.text.is_some()) {
            RICH_MAGIC
        } else {
            MAGIC
        }
        .to_vec();
        let mut put = |raw: &[u8]| {
            bytes.extend_from_slice(&(raw.len() as u64).to_le_bytes());
            bytes.extend_from_slice(raw);
        };
        put(&serde_json::to_vec(&self.board)?);
        for id in media_ids(&self.board) {
            put(&self.assets[&id]);
        }
        Ok(bytes)
    }
    // Reconstrói os dados a partir dos bytes recebidos.
    pub fn decode(raw: &[u8]) -> Result<Self> {
        let mut src = raw
            .strip_prefix(MAGIC).or_else(||raw.strip_prefix(V15_MAGIC))
            .or_else(||raw.strip_prefix(V13_MAGIC))
            .or_else(|| raw.strip_prefix(V12_MAGIC))
            .or_else(|| raw.strip_prefix(V10_MAGIC))
            .or_else(|| raw.strip_prefix(V9_MAGIC))
            .or_else(|| raw.strip_prefix(V8_MAGIC))
            .or_else(|| raw.strip_prefix(V6_MAGIC))
            .or_else(|| raw.strip_prefix(V5_MAGIC))
            .or_else(|| raw.strip_prefix(RICH_MAGIC))
            .or_else(|| raw.strip_prefix(NOTE_MAGIC))
            .context("Versão da seleção incompatível")?;
        let mut board: Board = serde_json::from_slice(read_chunk(&mut src)?)?;
        board.validate()?;
        board.retire_legacy();
        ensure!(
            !board.images.is_empty() && board.strokes.is_empty(),
            "Seleção inválida"
        );
        let mut assets = Assets::new();
        for id in media_ids(&board) {
            let data = read_chunk(&mut src)?;
            ensure!(!data.is_empty(), "Mídia ausente");
            assets.insert(id, Arc::new(data.to_vec()));
        }
        Ok(Self { board, assets })
    }
    /// Remapeia IDs de forma independente e só decodifica mídia ausente no destino.
    // Remapeia identificadores e reaproveita mídias iguais.
    pub fn prepare(mut self, next: Id, existing: &Assets, delta: Point) -> Result<Self> {
        let b = &mut self.board;
        let old: BTreeSet<_> = b
            .images
            .iter()
            .flat_map(|i| i.ids_pinos())
            .chain(b.images.iter().map(|i| i.group))
            .chain(b.images.iter().flat_map(|i| i.inner.iter().map(|g| g.0)))
            .chain(b.cords.iter().chain(&b.dormant).map(|c| c.id))
            .collect();
        let mut counter = next;
        let mut alloc = || -> Result<Id> {
            loop {
                let id = counter;
                counter = counter
                    .checked_add(1)
                    .filter(|n| *n < Id::MAX)
                    .context("Identificadores esgotados")?;
                if !old.contains(&id) {
                    return Ok(id);
                }
            }
        };
        let mut objects = HashMap::new();
        let mut groups = HashMap::new();
        let mut mapped = HashMap::new();
        let mut new = Assets::new();
        for image in &mut b.images {
            let id = alloc()?;
            objects.insert(image.id, id);
            image.id = id;
            for (pino, _) in &mut image.pinos_extras {
                let novo = alloc()?;
                objects.insert(*pino, novo);
                *pino = novo;
            }
            // O grupo nunca conserva uma referência ao quadro de origem.
            if image.group != 0 {
                if let std::collections::hash_map::Entry::Vacant(e) = groups.entry(image.group) {
                    e.insert(alloc()?);
                }
                image.group = groups[&image.group];
                for (id, _) in &mut image.inner {
                    if let std::collections::hash_map::Entry::Vacant(e) = groups.entry(*id) {
                        e.insert(alloc()?);
                    }
                    *id = groups[id];
                }
            }
            image.position = image.position + delta;
            if image.asset != 0 {
                let key = image.asset;
                image.asset = *mapped.entry(key).or_insert_with(|| {
                    let bytes = &self.assets[&key];
                    let equal = |other: &Arc<Vec<u8>>| Arc::ptr_eq(bytes, other) || bytes == other;
                    if existing.get(&key).is_some_and(equal) {
                        return key;
                    }
                    if let Some((&k, _)) = existing.iter().find(|(_, v)| equal(v)) {
                        return k;
                    }
                    new.insert(id, bytes.clone());
                    id
                });
            }
        }
        // Preserva apenas vínculos internos à seleção colada.
        for i in &mut b.images {
            if let Some(s) = &mut i.shape {
                for link in &mut s.links {
                    *link = link.and_then(|(id,n)| objects.get(&id).map(|&new| (new,n)));
                }
            }
        }
        for c in b.cords.iter_mut().chain(&mut b.dormant) {
            c.id = alloc()?;
            c.from = objects[&c.from];
            c.to = objects[&c.to];
        }
        b.next_id = counter;
        self.assets = new;
        Ok(self)
    }
    // Insere os elementos e devolve a seleção e mídias novas.
    pub fn append(self, dest: &mut Board) -> (BTreeSet<Id>, Assets) {
        let ids = self.board.images.iter().map(|i| i.id).collect();
        dest.next_id = self.board.next_id;
        dest.images.extend(self.board.images);
        dest.cords.extend(self.board.cords);
        dest.dormant.extend(self.board.dormant);
        (ids, self.assets)
    }
}
