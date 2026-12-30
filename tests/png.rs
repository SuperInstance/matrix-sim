use matrix_sim::experiment::mode_a_fixture_strip;
use matrix_sim::frame::Frame;
use matrix_sim::hash::fnv64;
use matrix_sim::png::{
    adler32, crc32, crc32_update, encode_strip_png, DEFAULT_GAP, DEFAULT_SCALE, SIGNATURE,
};

fn be32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn read_chunks(png: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
    let mut chunks = Vec::new();
    let mut p = 8usize;
    while p < png.len() {
        let len = be32(&png[p..p + 4]) as usize;
        let mut kind = [0u8; 4];
        kind.copy_from_slice(&png[p + 4..p + 8]);
        let data_start = p + 8;
        let data_end = data_start + len;
        let crc = be32(&png[data_end..data_end + 4]);
        let expected = crc32(&png[p + 4..data_end]);
        assert_eq!(crc, expected, "chunk {:?} crc", kind);
        chunks.push((kind, png[data_start..data_end].to_vec()));
        p = data_end + 4;
    }
    chunks
}

/// Inflate a zlib stream made only of stored deflate blocks; returns (raw, adler_be).
fn inflate_stored(zlib: &[u8]) -> (Vec<u8>, u32) {
    assert_eq!(zlib[0], 0x78);
    assert_eq!(zlib[1], 0x01);
    assert_eq!((u16::from(zlib[0]) << 8 | u16::from(zlib[1])) % 31, 0);
    let mut raw = Vec::new();
    let mut p = 2usize;
    loop {
        let header = zlib[p];
        assert_eq!(header & 0x06, 0, "only stored blocks (BTYPE = 00)");
        let len = u16::from_le_bytes([zlib[p + 1], zlib[p + 2]]) as usize;
        let nlen = u16::from_le_bytes([zlib[p + 3], zlib[p + 4]]);
        assert_eq!(nlen, !(len as u16));
        let start = p + 5;
        raw.extend_from_slice(&zlib[start..start + len]);
        p = start + len;
        if header & 1 == 1 {
            break;
        }
    }
    let adler = be32(&zlib[p..p + 4]);
    assert_eq!(p + 4, zlib.len(), "no trailing bytes in zlib stream");
    (raw, adler)
}

#[test]
fn checksum_reference_vectors() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(crc32(b""), 0);
    assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    assert_eq!(adler32(b""), 1);
    // incremental CRC equals one-shot CRC
    let mut state = 0xFFFF_FFFFu32;
    state = crc32_update(state, b"1234");
    state = crc32_update(state, b"56789");
    assert_eq!(!state, 0xCBF4_3926);
}

#[test]
fn png_strip_structure_roundtrip() {
    let mut f0 = Frame::EMPTY;
    f0.set(0, 0, true);
    f0.set(7, 12, true);
    let mut f1 = Frame::EMPTY;
    f1.set(3, 5, true);
    let frames = [f0, f1];
    let scale = 4usize;
    let gap = 2usize;
    let mut buf = vec![0u8; 200_000];
    let n = encode_strip_png(&frames, scale, gap, &mut buf).expect("encode");
    let png = &buf[..n];
    assert_eq!(&png[..8], &SIGNATURE);

    let chunks = read_chunks(png);
    let kinds: Vec<String> = chunks
        .iter()
        .map(|(k, _)| String::from_utf8_lossy(k).to_string())
        .collect();
    assert_eq!(kinds, vec!["IHDR", "IDAT", "IEND"]);

    let ihdr = &chunks[0].1;
    let img_w = be32(&ihdr[0..4]);
    let img_h = be32(&ihdr[4..8]);
    assert_eq!(img_w as usize, 2 * 8 * scale + gap);
    assert_eq!(img_h as usize, 13 * scale);
    assert_eq!(ihdr[8], 8); // bit depth
    assert_eq!(ihdr[9], 2); // RGB
    assert_eq!(&ihdr[10..13], &[0, 0, 0]);

    let (raw, adler) = inflate_stored(&chunks[1].1);
    assert_eq!(adler, adler32(&raw));
    assert_eq!(raw.len(), img_h as usize * (1 + img_w as usize * 3));
    // every scanline uses filter 0
    let stride = 1 + img_w as usize * 3;
    for y in 0..img_h as usize {
        assert_eq!(raw[y * stride], 0);
    }
    let px = |x: usize, y: usize| -> [u8; 3] {
        let base = y * stride + 1 + x * 3;
        [raw[base], raw[base + 1], raw[base + 2]]
    };
    // tile border (local x = 0) is GAP colour; tile interior shows ON/OFF colour
    assert_eq!(px(0, 0), [4, 6, 12]);
    assert_eq!(px(1, 1), [70, 140, 255]); // frame 0 pixel (0,0) is on
                                          // frame 0 pixel (1,0) is off -> interior at local (1..scale-2) of the second tile
    assert_eq!(px(scale + 1, 1), [14, 18, 30]);
    // last row, frame 0 last pixel (7,12) is on: interior x = 7*scale + 1
    let last_y = 12 * scale + 1; // inner_y true on first inner row of the last tile row
    assert_eq!(px(7 * scale + 1, last_y), [70, 140, 255]);
    // gap column between frames (x = 8*scale .. 8*scale+gap-1) is GAP colour
    assert_eq!(px(8 * scale, 5), [4, 6, 12]);
}

#[test]
fn png_rejects_bad_inputs() {
    let frames = [Frame::EMPTY; 2];
    let mut small = [0u8; 64];
    assert!(encode_strip_png(&frames, 4, 2, &mut small).is_none());
    let mut buf = vec![0u8; 100_000];
    assert!(encode_strip_png(&[], 4, 2, &mut buf).is_none());
    assert!(encode_strip_png(&frames, 2, 2, &mut buf).is_none());
    assert!(encode_strip_png(&frames, 4, 2, &mut buf[..100]).is_none());
}

#[test]
fn mode_a_strip_png_known_digest() {
    let mut frames = [Frame::EMPTY; 16];
    let n = mode_a_fixture_strip(&mut frames);
    assert_eq!(n, 4);
    let mut buf = vec![0u8; 1 << 20];
    let len = encode_strip_png(&frames[..n], DEFAULT_SCALE, DEFAULT_GAP, &mut buf).expect("encode");
    assert_eq!(len, 191_943);
    assert_eq!(fnv64(&buf[..len]), 0x8915_4303_7014_775d);
    // 4 frames x 96 px + 3 gaps x 8 px = 408; 13 x 12 = 156
    let chunks = read_chunks(&buf[..len]);
    assert_eq!(be32(&chunks[0].1[0..4]), 408);
    assert_eq!(be32(&chunks[0].1[4..8]), 156);
}
