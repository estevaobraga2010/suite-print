//! Attach the project's icon and Windows file metadata without an external SDK.
use windows_sys::Win32::System::LibraryLoader::*;
fn align(v: &mut Vec<u8>) {
    while v.len() % 4 != 0 {
        v.push(0);
    }
}
fn block(name: &str, len: u16, kind: u16, body: &[u8]) -> Vec<u8> {
    let mut v = vec![0, 0];
    v.extend(len.to_le_bytes());
    v.extend(kind.to_le_bytes());
    v.extend(utf(name));
    align(&mut v);
    v.extend(body);
    let total = v.len() as u16;
    v[..2].copy_from_slice(&total.to_le_bytes());
    v
}
fn utf(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}
fn version() -> Vec<u8> {
    let mut v: Vec<u8> = [
        0xfeef04bdu32,
        0x10000,
        0x20001,
        0x30000, // 3.0: low half of 2.1.3.0
        0x20001,
        0x30000, // 3.0: low half of 2.1.3.0
        0x3f,
        0,
        0x40004,
        1,
        0,
        0,
        0,
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    let mut values = vec![];
    for (k, s) in [
        ("CompanyName", "Estevão Braga"),
        ("FileDescription", "Suite Print"),
        ("FileVersion", "2.1.3.0"),
        ("ProductName", "Suite Print"),
        ("ProductVersion", "2.1.3.0"),
        ("OriginalFilename", "Suite Print.exe"),
    ] {
        let data = utf(s);
        align(&mut values);
        values.extend(block(k, (data.len() / 2) as u16, 1, &data));
    }
    v.extend(block(
        "StringFileInfo",
        0,
        1,
        &block("040904b0", 0, 1, &values),
    ));
    align(&mut v);
    v.extend(block(
        "VarFileInfo",
        0,
        1,
        &block("Translation", 4, 0, &[9, 4, 176, 4]),
    ));
    block("VS_VERSION_INFO", 52, 0, &v)
}
fn main() {
    unsafe {
        let ico = include_bytes!("../../assets/SuitePrint.ico");
        let filename: Vec<_> = "Suite Print.exe".encode_utf16().chain([0]).collect();
        std::fs::copy("target/release/suiteprint.exe", "Suite Print.exe").unwrap();
        let h = BeginUpdateResourceW(filename.as_ptr(), 0);
        assert!(!h.is_null());
        let add = |kind: usize, id: usize, bytes: &[u8]| {
            assert_ne!(
                UpdateResourceW(
                    h,
                    kind as _,
                    id as _,
                    0,
                    bytes.as_ptr().cast(),
                    bytes.len() as u32
                ),
                0
            );
        };
        let mut group = ico[..6].to_vec();
        for i in 0..u16::from_le_bytes([ico[4], ico[5]]) as usize {
            let entry = &ico[6 + i * 16..][..16];
            let n = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
            let off = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
            group.extend(&entry[..12]);
            group.extend(((i + 1) as u16).to_le_bytes());
            add(3, i + 1, &ico[off..off + n]);
        }
        add(14, 1, &group);
        add(16, 1, &version());
        assert_ne!(EndUpdateResourceW(h, 0), 0);
    }
}
