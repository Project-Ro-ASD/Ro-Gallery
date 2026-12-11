//! Adalet (justified) ızgara düzeni: satırlar Rust'ta O(n) hesaplanır (`src/grid.cpp` `relayout`).
//!
//! Model satırı ya bir tarih başlığıdır ya da yan yana dizilmiş bir fotoğraf satırı. Hücrelerin
//! konumu satır içinde, istenince (`cells`) hesaplanır; bellekte yalnızca satır başına küçük bir kayıt durur.

/// Düzen ölçüleri (mantıksal piksel). Değerleri QML belirler (token ve yazı tipi ölçülerinden).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Params {
    pub width: f64,
    pub row_h: f64,
    pub gap: f64,
    pub margin_x: f64,
    /// Başlık satırının toplam yüksekliği (etiket, alt etiket ve altındaki boşluk).
    pub header_h: f64,
    /// Bir grubun son satırından sonraki ek boşluk.
    pub group_gap: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            width: 0.0,
            row_h: 190.0,
            gap: 4.0,
            margin_x: 24.0,
            header_h: 66.0,
            group_gap: 16.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    /// Grup başlığı (grup sırası).
    Header(u32),
    /// Görüntü sırasındaki `first` indisinden başlayan `count` fotoğraf.
    Photos { first: u32, count: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub kind: RowKind,
    /// Fotoğraf hücrelerinin yüksekliği (başlıkta 0).
    pub cell_h: f32,
    /// Temsilcinin toplam yüksekliği (hücre + aralık).
    pub height: f32,
}

/// Görüntü sırasında ardışık bir tarih grubu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupSpan {
    pub label: String,
    pub subtitle: String,
    pub start: u32,
    pub len: u32,
}

const MIN_ASPECT: f64 = 0.25;
const MAX_ASPECT: f64 = 5.0;

/// Çok uç oranlar sınırlanır (C++ ile aynı).
pub fn clamp_aspect(a: f64) -> f64 {
    a.clamp(MIN_ASPECT, MAX_ASPECT)
}

/// Verilen gruplar için satırları hesaplar. `aspect(i)` görüntü sırasındaki `i`. fotoğrafın en-boy oranıdır.
pub fn compute(groups: &[GroupSpan], aspect: &dyn Fn(u32) -> f64, p: &Params) -> Vec<Row> {
    let avail = (p.width - 2.0 * p.margin_x).max(240.0);
    let mut rows = Vec::new();
    for (gi, g) in groups.iter().enumerate() {
        rows.push(Row {
            kind: RowKind::Header(gi as u32),
            cell_h: 0.0,
            height: p.header_h as f32,
        });
        let end = g.start + g.len;
        let mut first = g.start;
        let mut row_x = 0.0;
        let flush = |first: u32, count: u32, last: bool, rows: &mut Vec<Row>| {
            let sum: f64 = (first..first + count)
                .map(|i| clamp_aspect(aspect(i)))
                .sum();
            let mut h = (avail - p.gap * f64::from(count - 1)) / sum;
            h = if last {
                h.min(p.row_h)
            } else {
                h.clamp(p.row_h * 0.72, p.row_h * 1.35)
            };
            rows.push(Row {
                kind: RowKind::Photos { first, count },
                cell_h: h as f32,
                height: (h + p.gap) as f32,
            });
        };
        let mut count = 0;
        for i in g.start..end {
            count += 1;
            row_x += clamp_aspect(aspect(i)) * p.row_h + p.gap;
            if row_x >= avail {
                flush(first, count, false, &mut rows);
                first = i + 1;
                count = 0;
                row_x = 0.0;
            }
        }
        if count > 0 {
            flush(first, count, true, &mut rows);
        }
        if let Some(last) = rows.last_mut() {
            last.height += p.group_gap as f32;
        }
    }
    rows
}

/// Bir fotoğraf satırındaki hücrelerin `(x, genişlik)` değerleri.
pub fn cell_extents(
    first: u32,
    count: u32,
    cell_h: f32,
    p: &Params,
    aspect: &dyn Fn(u32) -> f64,
) -> Vec<(f64, f64)> {
    let h = f64::from(cell_h);
    let mut x = p.margin_x;
    let mut out = Vec::with_capacity(count as usize);
    for i in first..first + count {
        let w = clamp_aspect(aspect(i)) * h;
        out.push((x, w));
        x += w + p.gap;
    }
    out
}

/// Görüntü sırasındaki `index`. fotoğrafı içeren fotoğraf satırının sırası.
pub fn row_of_photo(rows: &[Row], groups: &[GroupSpan], index: u32) -> Option<usize> {
    let key = |r: &Row| match r.kind {
        RowKind::Header(g) => groups[g as usize].start,
        RowKind::Photos { first, .. } => first,
    };
    let p = rows.partition_point(|r| key(r) <= index);
    let r = p.checked_sub(1)?;
    match rows[r].kind {
        RowKind::Photos { first, count } if index < first + count => Some(r),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groups(lens: &[u32]) -> Vec<GroupSpan> {
        let mut start = 0;
        lens.iter()
            .map(|&len| {
                let g = GroupSpan {
                    label: String::new(),
                    subtitle: String::new(),
                    start,
                    len,
                };
                start += len;
                g
            })
            .collect()
    }

    #[test]
    fn rows_fill_width_and_last_row_is_capped() {
        let p = Params {
            width: 1000.0,
            ..Params::default()
        };
        let g = groups(&[20]);
        let rows = compute(&g, &|_| 1.5, &p);
        assert!(matches!(rows[0].kind, RowKind::Header(0)));
        let avail = 1000.0 - 48.0;
        for r in &rows[1..rows.len() - 1] {
            let RowKind::Photos { first, count } = r.kind else {
                panic!()
            };
            let ext = cell_extents(first, count, r.cell_h, &p, &|_| 1.5);
            let total: f64 = ext.iter().map(|e| e.1).sum::<f64>() + p.gap * f64::from(count - 1);
            assert!((total - avail).abs() < 0.5, "{total} != {avail}");
        }
        let last = rows.last().unwrap();
        assert!(f64::from(last.cell_h) <= p.row_h + 0.01);
        let photos: u32 = rows
            .iter()
            .map(|r| match r.kind {
                RowKind::Photos { count, .. } => count,
                RowKind::Header(_) => 0,
            })
            .sum();
        assert_eq!(photos, 20);
    }

    #[test]
    fn headers_per_group_and_row_lookup() {
        let p = Params {
            width: 800.0,
            ..Params::default()
        };
        let g = groups(&[3, 5, 1]);
        let rows = compute(&g, &|_| 1.0, &p);
        assert_eq!(
            rows.iter()
                .filter(|r| matches!(r.kind, RowKind::Header(_)))
                .count(),
            3
        );
        for i in 0..9 {
            let r = row_of_photo(&rows, &g, i).unwrap();
            let RowKind::Photos { first, count } = rows[r].kind else {
                panic!()
            };
            assert!(first <= i && i < first + count);
        }
        assert_eq!(row_of_photo(&rows, &g, 9), None);
    }

    #[test]
    fn empty_input_has_no_rows() {
        assert!(compute(&[], &|_| 1.0, &Params::default()).is_empty());
    }
}
