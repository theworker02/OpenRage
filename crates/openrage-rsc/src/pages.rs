// A missing page is how the basement ends up in the penthouse.
//! Page-flag size decode — ORKB `fmt.rsc7.page-flags`.
//!
//! Algorithm from public CodeWalker `GetSizeFromFlags` (dexfx form),
//! itself documenting community/Neodymium-era packing.

/// Decode system or graphics flags into byte size.
pub fn page_size_from_flags(flags: u32) -> usize {
    let s0 = ((flags >> 27) & 0x1) << 0;
    let s1 = ((flags >> 26) & 0x1) << 1;
    let s2 = ((flags >> 25) & 0x1) << 2;
    let s3 = ((flags >> 24) & 0x1) << 3;
    let s4 = ((flags >> 17) & 0x7F) << 4;
    let s5 = ((flags >> 11) & 0x3F) << 5;
    let s6 = ((flags >> 7) & 0xF) << 6;
    let s7 = ((flags >> 5) & 0x3) << 7;
    let s8 = ((flags >> 4) & 0x1) << 8;
    let ss = flags & 0xF;
    let base_size = 0x200u32 << ss;
    let pages = s0 + s1 + s2 + s3 + s4 + s5 + s6 + s7 + s8;
    (base_size * pages) as usize
}

/// Encode a byte size into RSC page flags.
///
/// Prefers `ss=0` (512-byte pages). Uses the public `GetSizeFromFlags` page-count
/// fields (s0..s8) so arbitrary multiples of the base size can be represented
/// (needed for large drawable fixtures).
pub fn flags_for_size(size: usize) -> Option<u32> {
    if size == 0 {
        return Some(0);
    }
    for ss in 0..16u32 {
        let base = 0x200usize << ss;
        if size % base != 0 {
            continue;
        }
        let pages = size / base;
        if let Some(page_bits) = encode_page_count(pages) {
            return Some(page_bits | ss);
        }
    }
    None
}

/// Pack a page count into the s0..s8 bit fields used by `page_size_from_flags`.
fn encode_page_count(mut pages: usize) -> Option<u32> {
    if pages == 0 || pages > 0x1FF {
        // Practical fixture bound; retail archives stay well under this.
        return None;
    }
    let mut flags = 0u32;
    // Greedy from largest contribution: s4 (×16, 7 bits), s5 (×32, 6 bits), …
    // Field layout mirrors page_size_from_flags.
    let s4 = (pages / 16).min(0x7F);
    flags |= (s4 as u32) << 17;
    pages -= s4 * 16;

    let s5 = (pages / 32).min(0x3F);
    // Note: s5 contributes pages<<5 in the decoder: ((flags>>11)&0x3F)<<5
    // so the stored value is pages/32.
    flags |= (s5 as u32) << 11;
    pages -= s5 * 32;

    let s6 = (pages / 64).min(0xF);
    flags |= (s6 as u32) << 7;
    pages -= s6 * 64;

    let s7 = (pages / 128).min(0x3);
    flags |= (s7 as u32) << 5;
    pages -= s7 * 128;

    let s8 = (pages / 256).min(0x1);
    flags |= (s8 as u32) << 4;
    pages -= s8 * 256;

    // Remaining must fit in s0..s3 which contribute 1,2,4,8 pages.
    if pages >= 8 {
        flags |= 1 << 24; // s3
        pages -= 8;
    }
    if pages >= 4 {
        flags |= 1 << 25; // s2
        pages -= 4;
    }
    if pages >= 2 {
        flags |= 1 << 26; // s1
        pages -= 2;
    }
    if pages >= 1 {
        flags |= 1 << 27; // s0
        pages -= 1;
    }
    if pages != 0 {
        return None;
    }
    Some(flags)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_example_8192() {
        // size:8192, ss:0, s4:1
        let flags = 1u32 << 17;
        assert_eq!(page_size_from_flags(flags), 8192);
        assert_eq!(flags_for_size(8192), Some(flags));
    }

    #[test]
    fn roundtrip_common() {
        for sz in [0x2000usize, 0x4000, 0x8000, 47616, 49152] {
            let f = flags_for_size(sz).expect("encode");
            assert_eq!(page_size_from_flags(f), sz);
        }
    }
}
