//! Icône d'un exécutable Windows, lue dans ses ressources sans API Windows (Linux, macOS).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Ressources lues au plus : un exe de jeu peut faire plusieurs Go, ses icônes jamais.
const MAX_RESOURCES: u64 = 64 * 1024 * 1024;
const RT_ICON: u32 = 3;
const RT_GROUP_ICON: u32 = 14;

fn u16le(b: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_le_bytes(b.get(i..i.checked_add(2)?)?.try_into().ok()?) as usize)
}

fn u32le(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?) as usize)
}

fn read_at(f: &mut File, at: u64, len: u64) -> Option<Vec<u8>> {
    let mut out = vec![];
    f.seek(SeekFrom::Start(at)).ok()?;
    f.take(len).read_to_end(&mut out).ok()?;
    Some(out)
}

/// Section qui contient les ressources, son adresse virtuelle et le décalage de la racine.
fn resources(f: &mut File) -> Option<(Vec<u8>, usize, usize)> {
    let head = read_at(f, 0, 64)?;
    if !head.starts_with(b"MZ") {
        return None;
    }
    let pe = read_at(f, u32le(&head, 0x3c)? as u64, 24 + 512 + 96 * 40)?;
    if !pe.starts_with(b"PE\0\0") {
        return None;
    }
    let (sections, opt_len) = (u16le(&pe, 6)?, u16le(&pe, 20)?);
    let dirs = match u16le(&pe, 24)? {
        0x10b => 24 + 96,
        0x20b => 24 + 112,
        _ => return None,
    };
    let rva = u32le(&pe, dirs + 2 * 8).filter(|r| *r > 0)?;
    (0..sections).find_map(|i| {
        let s = 24 + opt_len + i * 40;
        let (vsize, va, raw_len, raw) = (u32le(&pe, s + 8)?, u32le(&pe, s + 12)?, u32le(&pe, s + 16)?, u32le(&pe, s + 20)?);
        (rva >= va && rva - va < vsize.max(raw_len)).then_some(())?;
        Some((read_at(f, raw as u64, (raw_len as u64).min(MAX_RESOURCES))?, va, rva - va))
    })
}

/// Entrées (identifiant, décalage, sous-dossier ?) d'un dossier de ressources.
fn entries(b: &[u8], root: usize, dir: usize) -> Vec<(u32, usize, bool)> {
    let at = root.saturating_add(dir);
    let count = u16le(b, at + 12).unwrap_or(0) + u16le(b, at + 14).unwrap_or(0);
    (0..count.min(4096))
        .map_while(|i| {
            let (id, to) = (u32le(b, at + 16 + i * 8)?, u32le(b, at + 20 + i * 8)?);
            Some((id as u32, to & 0x7fff_ffff, to & 0x8000_0000 != 0))
        })
        .collect()
}

/// Données d'une ressource : type, puis identifiant (`None` : le premier), puis première langue.
fn resource(b: &[u8], va: usize, root: usize, kind: u32, id: Option<u32>) -> Option<&[u8]> {
    let of_kind = entries(b, root, 0).into_iter().find(|(k, _, dir)| *k == kind && *dir)?.1;
    let named = entries(b, root, of_kind).into_iter().find(|(i, _, dir)| *dir && id.is_none_or(|x| x == *i))?.1;
    let leaf = entries(b, root, named).into_iter().find(|(_, _, dir)| !*dir)?.1;
    // L'adresse des données est virtuelle, pas relative aux ressources.
    let start = u32le(b, root + leaf)?.checked_sub(va)?;
    b.get(start..start.checked_add(u32le(b, root + leaf + 4)?)?)
}

/// La plus grande icône du premier groupe, en PNG.
pub fn extract(path: &Path) -> Option<Vec<u8>> {
    let (b, va, root) = resources(&mut File::open(path).ok()?)?;
    let group = resource(&b, va, root, RT_GROUP_ICON, None)?;
    let mut icons: Vec<(usize, usize, u32)> = (0..u16le(group, 4)?)
        .map_while(|i| {
            let e = group.get(6 + i * 14..20 + i * 14)?;
            // Une largeur de 0 veut dire 256.
            let w = if e[0] == 0 { 256 } else { e[0] as usize };
            Some((w, u16le(e, 6)?, u16le(e, 12)? as u32))
        })
        .collect();
    icons.sort_unstable_by(|a, b| b.cmp(a));
    icons.into_iter().find_map(|(_, _, id)| to_png(resource(&b, va, root, RT_ICON, Some(id))?))
}

fn to_png(data: &[u8]) -> Option<Vec<u8>> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        // Vérifié avant d'être mis en cache.
        return png::Decoder::new(data).read_info().ok().map(|_| data.to_vec());
    }
    let (w, h, px) = dib(data)?;
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, w as u32, h as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().ok()?.write_image_data(&px).ok()?;
    Some(out)
}

/// Image d'icône BMP : hauteur doublée (couleurs puis masque), lignes de bas en haut.
fn dib(d: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let (header, w, h) = (u32le(d, 0)?, u32le(d, 4)?, u32le(d, 8)? / 2);
    let (bits, packed) = (u16le(d, 14)?, u32le(d, 16)?);
    if packed != 0 || !(1..=1024).contains(&w) || !(1..=1024).contains(&h) || !matches!(bits, 1 | 4 | 8 | 24 | 32) {
        return None;
    }
    let colors = if bits > 8 { 0 } else { Some(u32le(d, 32)?).filter(|n| (1..=256).contains(n)).unwrap_or(1 << bits) };
    let palette = d.get(header..header.checked_add(colors * 4)?)?;
    let stride = (w * bits).div_ceil(32) * 4;
    let image = d.get(header + colors * 4..)?;
    let rows = image.get(..stride * h)?;
    let mask = image.get(stride * h..).unwrap_or_default();
    let mask_stride = w.div_ceil(32) * 4;
    let mut px = Vec::with_capacity(w * h * 4);
    for y in (0..h).rev() {
        let row = &rows[y * stride..(y + 1) * stride];
        for x in 0..w {
            let bgra = match bits {
                32 => [row[x * 4], row[x * 4 + 1], row[x * 4 + 2], row[x * 4 + 3]],
                24 => [row[x * 3], row[x * 3 + 1], row[x * 3 + 2], 0],
                _ => {
                    let i = (row[x * bits / 8] >> (8 - bits - (x * bits) % 8)) as usize & ((1 << bits) - 1);
                    let c = palette.get(i * 4..i * 4 + 3)?;
                    [c[0], c[1], c[2], 0]
                }
            };
            px.extend([bgra[2], bgra[1], bgra[0], bgra[3]]);
        }
    }
    // Pas de transparence dans les couleurs : c'est le masque qui la donne.
    if px.iter().skip(3).step_by(4).all(|a| *a == 0) {
        for (i, a) in px.iter_mut().skip(3).step_by(4).enumerate() {
            let (x, y) = (i % w, h - 1 - i / w);
            let hidden = mask.get(y * mask_stride + x / 8).is_some_and(|m| m & (0x80 >> (x % 8)) != 0);
            *a = if hidden { 0 } else { 255 };
        }
    }
    Some((w, h, px))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn le32(v: &[u32]) -> Vec<u8> {
        v.iter().flat_map(|x| x.to_le_bytes()).collect()
    }

    /// Petit PE32+ : une section de ressources avec un groupe d'une icône.
    fn exe(icon: &[u8]) -> Vec<u8> {
        const VA: u32 = 0x2000;
        let dir = |id: u32, to: u32, sub: bool| {
            let mut d = le32(&[0, 0, 0, 1 << 16]);
            d.extend(le32(&[id, to | if sub { 0x8000_0000 } else { 0 }]));
            d
        };
        // Racine (2 types) : 32 octets ; puis 4 dossiers de 24 et 2 feuilles de 16.
        let mut r = le32(&[0, 0, 0, 2 << 16, RT_ICON, 32 | 0x8000_0000, RT_GROUP_ICON, 56 | 0x8000_0000]);
        r.extend(dir(7, 80, true));
        r.extend(dir(1, 104, true));
        r.extend(dir(1033, 128, false));
        r.extend(dir(1033, 144, false));
        let group = [&[0u8, 0, 1, 0, 1, 0, 2, 2, 0, 0, 1, 0, 32, 0][..], &(icon.len() as u32).to_le_bytes(), &[7, 0]].concat();
        r.extend(le32(&[VA + 180, icon.len() as u32, 0, 0]));
        r.extend(le32(&[VA + 160, group.len() as u32, 0, 0]));
        r.extend(&group);
        assert_eq!(r.len(), 180);
        r.extend(icon);
        let mut out = vec![0u8; 0x400];
        out[..2].copy_from_slice(b"MZ");
        out[0x3c] = 0x40;
        out[0x40..0x44].copy_from_slice(b"PE\0\0");
        out[0x46] = 1; // une section
        out[0x54] = 240; // en-tête facultatif
        out[0x58..0x5a].copy_from_slice(&0x20bu16.to_le_bytes());
        let dirs = 0x58 + 112 + 16;
        out[dirs..dirs + 8].copy_from_slice(&le32(&[VA, r.len() as u32]));
        let s = 0x58 + 240 + 8;
        out[s..s + 16].copy_from_slice(&le32(&[r.len() as u32, VA, r.len() as u32, 0x400]));
        out.extend(r);
        out
    }

    fn icon_of(bytes: &[u8]) -> Option<Vec<u8>> {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("jeu.exe");
        std::fs::write(&p, bytes).unwrap();
        extract(&p)
    }

    fn pixels(png: &[u8]) -> Vec<u8> {
        let mut r = png::Decoder::new(png).read_info().unwrap();
        let mut px = vec![0; r.output_buffer_size()];
        r.next_frame(&mut px).unwrap();
        px
    }

    /// 2 x 2, lignes de bas en haut, avec son masque.
    fn bmp(bits: u32, body: &[u8], mask: [u8; 2]) -> Vec<u8> {
        let mut d = le32(&[40, 2, 4, 1 | bits << 16, 0, 0, 0, 0, 0, 0]);
        d.extend(body);
        d.extend([mask[0], 0, 0, 0, mask[1], 0, 0, 0]);
        d
    }

    #[test]
    fn icone_png_telle_quelle() {
        let png = to_png(&bmp(32, &[9; 16], [0, 0])).unwrap();
        assert_eq!(icon_of(&exe(&png)).unwrap(), png);
    }

    #[test]
    fn icone_bmp_32_bits() {
        let body = [1, 2, 3, 255, 4, 5, 6, 128, 7, 8, 9, 255, 10, 11, 12, 255];
        let px = pixels(&icon_of(&exe(&bmp(32, &body, [0, 0]))).unwrap());
        assert_eq!(px, [9, 8, 7, 255, 12, 11, 10, 255, 3, 2, 1, 255, 6, 5, 4, 128]);
    }

    #[test]
    fn icone_bmp_24_bits_et_masque() {
        // Première ligne du fichier : celle du bas ; son pixel de gauche est masqué.
        let body = [1, 2, 3, 4, 5, 6, 0, 0, 7, 8, 9, 10, 11, 12, 0, 0];
        let px = pixels(&to_png(&bmp(24, &body, [0x80, 0])).unwrap());
        assert_eq!(px, [9, 8, 7, 255, 12, 11, 10, 255, 3, 2, 1, 0, 6, 5, 4, 255]);
    }

    #[test]
    fn fichiers_abimes() {
        assert!(icon_of(b"pas un exe").is_none());
        let ok = exe(&bmp(32, &[9; 16], [0, 0]));
        for len in (0..ok.len()).step_by(7) {
            let _ = icon_of(&ok[..len]); // jamais de panique
        }
        assert!(icon_of(&ok[..0x420]).is_none());
    }
}
