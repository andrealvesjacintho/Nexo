use anyhow::{Context, Result, bail};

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
