// Intercâmbio com a área de transferência Win32.
use anyhow::{Context, Result, bail};
use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::PathBuf};
use windows::{
    Win32::{
        Foundation::*,
        System::{DataExchange::*, Memory::*, Ole::*},
        UI::Shell::*,
    },
    core::w,
};

// Extrai os caminhos do pacote de arquivos do Windows.
pub fn drop_paths(drop: HDROP) -> Vec<PathBuf> {
    unsafe {
        let count = DragQueryFileW(drop, u32::MAX, None);
        (0..count)
            .filter_map(|index| {
                let size = DragQueryFileW(drop, index, None);
                let mut buffer = vec![0u16; size as usize + 1];
                let len = DragQueryFileW(drop, index, Some(&mut buffer));
                (len > 0).then(|| PathBuf::from(OsString::from_wide(&buffer[..len as usize])))
            })
            .collect()
    }
}
// Lê caracteres Unicode para o diálogo.
pub fn read_text(hwnd: HWND) -> Result<Vec<u16>> {
    if cfg!(test) {
        bail!("Leitura real desativada em testes");
    }
    unsafe {
        OpenClipboard(Some(hwnd)).context("Área de transferência em uso")?;
        let bytes = read_global(CF_UNICODETEXT.0 as u32);
        let _ = CloseClipboard();
        Ok(bytes?
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .take_while(|&c| c >= 32)
            .take(8192)
            .collect())
    }
}

pub enum Content {
    Selection(Vec<u8>),
    Images(Vec<PathBuf>, Vec<Vec<u8>>),
    Text(String),
    Url(String),
    Rich(crate::rich::RichText),
}

// Registra o formato privado de seleção.
fn selection_format() -> Result<u32> {
    let format = unsafe { RegisterClipboardFormatW(w!("Nexo.Selection.v1")) };
    if format == 0 {
        bail!("O Windows não registrou o formato de seleção.");
    }
    Ok(format)
}

// Publica a seleção no formato interno.
pub fn write_selection(hwnd: HWND, bytes: &[u8]) -> Result<()> {
    write_data(hwnd, &[(selection_format()?, bytes)])
}
// Registra o formato privado de texto rico.
fn rich_format() -> u32 {
    unsafe { RegisterClipboardFormatW(w!("Nexo.RichText.v1")) }
}
// Publica texto Unicode e trechos internos na mesma operação.
pub fn write_text(hwnd: HWND, text: &crate::rich::RichText) -> Result<()> {
    let plain: Vec<u8> = text
        .text
        .replace('\n', "\r\n")
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    let rich = serde_json::to_vec(text)?;
    let fmt = rich_format();
    if fmt == 0 {
        bail!("Formato de texto indisponível.")
    }
    write_data(hwnd, &[(CF_UNICODETEXT.0 as u32, &plain), (fmt, &rich)])
}
// Transfere ao Windows a posse dos formatos publicados.
fn write_data(hwnd: HWND, parts: &[(u32, &[u8])]) -> Result<()> {
    // Testes nunca devem escrever na área de transferência da sessão interativa.
    if cfg!(test) {
        bail!("Publicação desativada em testes");
    }
    struct Pending(HGLOBAL);
    impl Drop for Pending {
        // Libera os recursos ao encerrar o proprietário.
        fn drop(&mut self) {
            unsafe {
                let _ = GlobalFree(Some(self.0));
            }
        }
    }
    unsafe {
        let mut ready = vec![];
        for &(fmt, bytes) in parts {
            let memory = Pending(GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len())?);
            let start = GlobalLock(memory.0);
            if start.is_null() {
                bail!("Memória insuficiente para a seleção.")
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), start.cast::<u8>(), bytes.len());
            let _ = GlobalUnlock(memory.0);
            ready.push((fmt, memory));
        }
        OpenClipboard(Some(hwnd)).context("Área de transferência em uso")?;
        let result = (|| -> Result<()> {
            EmptyClipboard()?;
            for (fmt, memory) in ready {
                SetClipboardData(fmt, Some(HANDLE(memory.0.0)))?;
                std::mem::forget(memory);
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        result
    }
}
// Lê o conteúdo disponível no Windows.
pub fn read(hwnd: HWND) -> Result<Content> {
    if cfg!(test) {
        bail!("Leitura real desativada em testes");
    }
    unsafe {
        OpenClipboard(Some(hwnd)).context("Área de transferência em uso")?;
        let result = read_open();
        let _ = CloseClipboard();
        result
    }
}
// Distingue endereços HTTP e texto Unicode.
fn external_text(bytes: &[u8]) -> Content {
    let utf16: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .take_while(|&u| u != 0)
        .collect();
    let s = String::from_utf16_lossy(&utf16);
    let t = s.trim();
    if !t.chars().any(char::is_whitespace)
        && t.split_once("://").is_some_and(|(scheme, rest)| {
            !rest.is_empty()
                && (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
        })
    {
        Content::Url(t.to_owned())
    } else {
        Content::Text(s)
    }
}
// Detecta formatos com a área de transferência aberta.
unsafe fn read_open() -> Result<Content> {
    unsafe {
        let internal = selection_format()?;
        if IsClipboardFormatAvailable(internal).is_ok() {
            return Ok(Content::Selection(read_global(internal)?));
        }
        let fmt = rich_format();
        if fmt != 0
            && let Ok(raw) = read_global(fmt)
            && let Ok(r) = serde_json::from_slice::<crate::rich::RichText>(
                raw.split(|&v| v == 0).next().unwrap_or_default(),
            )
            && r.valid()
        {
            return Ok(Content::Rich(r));
        }
        // HTML e RTF externos não transportam formatação. Arquivos têm prioridade sobre seus nomes.
        if IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_err()
            && (IsClipboardFormatAvailable(RegisterClipboardFormatW(w!("HTML Format"))).is_ok()
                || IsClipboardFormatAvailable(RegisterClipboardFormatW(w!("Rich Text Format")))
                    .is_ok())
            && let Ok(bytes) = read_global(CF_UNICODETEXT.0 as u32)
        {
            let text = external_text(&bytes);
            if !matches!(&text, Content::Text(s) if s.trim().is_empty()) {
                return Ok(text);
            }
        }
        let png = RegisterClipboardFormatW(w!("PNG"));
        if png != 0
            && let Ok(bytes) = read_global(png)
        {
            return Ok(Content::Images(vec![], vec![bytes]));
        }
        if let Ok(handle) = GetClipboardData(CF_HDROP.0 as u32) {
            return Ok(Content::Images(drop_paths(HDROP(handle.0)), vec![]));
        }
        for format in [CF_DIBV5, CF_DIB] {
            if let Ok(data) = read_global(format.0 as u32)
                && let Ok(bmp) = dib_to_bmp(&data)
            {
                return Ok(Content::Images(vec![], vec![bmp]));
            }
        }
        if let Ok(bytes) = read_global(CF_UNICODETEXT.0 as u32) {
            return Ok(external_text(&bytes));
        }
        bail!("Não há conteúdo compatível na área de transferência.")
    }
}
// Copia o bloco global enquanto o identificador é válido.
unsafe fn read_global(format: u32) -> Result<Vec<u8>> {
    unsafe {
        let handle = GetClipboardData(format)?;
        let global = HGLOBAL(handle.0);
        let ptr = GlobalLock(global);
        if ptr.is_null() {
            bail!("Não foi possível acessar a área de transferência.");
        }
        let size = GlobalSize(global);
        let data = std::slice::from_raw_parts(ptr.cast::<u8>(), size).to_vec();
        let _ = GlobalUnlock(global);
        Ok(data)
    }
}

/// O DIB da área de transferência não inclui BITMAPFILEHEADER.
// Reconstrói o cabeçalho de arquivo ausente no DIB.
pub(crate) fn dib_to_bmp(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 40 {
        bail!("Formato de bitmap inválido.");
    }
    let u32at = |i| u32::from_le_bytes(data[i..i + 4].try_into().unwrap());
    let header = u32at(0) as usize;
    if header < 40 || header > data.len() {
        bail!("Cabeçalho de bitmap inválido.");
    }
    let depth = u16::from_le_bytes(data[14..16].try_into().unwrap());
    let compression = u32at(16);
    let colors = u32at(32) as usize;
    let palette = if colors != 0 {
        colors
    } else if depth <= 8 {
        1usize << depth
    } else {
        0
    };
    let masks = if header == 40 && compression == 3 {
        12
    } else if header == 40 && compression == 6 {
        16
    } else {
        0
    };
    // O passo validado permite ignorar máscaras extras em cabeçalhos V5.
    let offset = 14usize
        .checked_add(header + palette * 4 + masks)
        .context("Bitmap muito grande")?;
    let total = 14usize
        .checked_add(data.len())
        .context("Bitmap muito grande")?;
    if offset > total || total > u32::MAX as usize {
        bail!("Bitmap inválido.");
    }
    let stride = (u32at(4) as usize * depth as usize).div_ceil(32) * 4;
    let expected = stride.checked_mul((u32at(8) as i32).unsigned_abs() as usize);
    let offset = if header >= 108
        && compression == 3
        && expected == Some(total.saturating_sub(offset + 12))
        && data.get(header..header + 12) == data.get(40..52)
    {
        offset + 12
    } else {
        offset
    };
    let mut result = Vec::with_capacity(total);
    result.extend(b"BM");
    result.extend((total as u32).to_le_bytes());
    result.extend([0u8; 4]);
    result.extend((offset as u32).to_le_bytes());
    result.extend(data);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    // Teste de regressão de intercâmbio com a área de transferência win32 com verificação das condições esperadas.
    fn dib_offset_accounts_for_masks() {
        let mut dib = vec![0u8; 56];
        dib[..4].copy_from_slice(&40u32.to_le_bytes());
        dib[14..16].copy_from_slice(&32u16.to_le_bytes());
        dib[16..20].copy_from_slice(&3u32.to_le_bytes());
        let bmp = dib_to_bmp(&dib).unwrap();
        assert_eq!(&bmp[..2], b"BM");
        assert_eq!(u32::from_le_bytes(bmp[10..14].try_into().unwrap()), 66);
    }
}
#[test]
// Teste de regressão de intercâmbio com a área de transferência win32 com verificação das condições esperadas.
fn v5_duplicate_masks_arent_pixels() {
    let mut data = vec![0u8; 140];
    for (off, val) in [
        (0, 124u32),
        (4, 1),
        (8, 1),
        (14, 32),
        (16, 3),
        (40, 0xff0000),
        (124, 0xff0000),
    ] {
        data[off..off + 4].copy_from_slice(&val.to_le_bytes());
    }
    let bitmap = dib_to_bmp(&data).unwrap();
    assert_eq!(u32::from_le_bytes(bitmap[10..14].try_into().unwrap()), 150);
}
#[test]
// Teste de regressão de intercâmbio com a área de transferência win32 com verificação das condições esperadas.
fn recognizes_web_url_and_preserves_unicode_and_newlines() {
    let decode = |s: &str| {
        external_text(
            &s.encode_utf16()
                .chain([0, 42])
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>(),
        )
    };
    assert!(matches!(
        decode("HTTPS://example.org/ação"),
        Content::Url(_)
    ));
    let t = "Ação 🎨\r\nhttps://example.org";
    assert!(matches!(decode(t),Content::Text(s) if s==t));
}
