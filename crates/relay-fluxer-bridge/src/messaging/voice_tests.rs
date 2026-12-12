use super::*;

struct Page {
    flags: u8,
    granule: u64,
    sequence: u32,
    packets: Vec<Vec<u8>>,
    /// The last packet continues on the next page.
    open: bool,
}

/// A strict reader for the pages `to_ogg_opus` writes: checks the capture
/// pattern, the CRC and the lacing.
fn read_pages(mut bytes: &[u8]) -> Vec<Page> {
    let mut pages = Vec::new();
    while !bytes.is_empty() {
        assert!(bytes.starts_with(b"OggS"), "capture pattern");
        assert_eq!(bytes[4], 0, "version");
        let count = bytes[26] as usize;
        let lacing = &bytes[27..27 + count];
        let body: usize = lacing.iter().map(|&b| b as usize).sum();
        let length = 27 + count + body;
        let mut copy = bytes[..length].to_vec();
        let stored = u32::from_le_bytes(copy[22..26].try_into().unwrap());
        copy[22..26].fill(0);
        assert_eq!(ogg_crc(&copy), stored, "crc of page {}", pages.len());
        let mut packets = Vec::new();
        let mut current = Vec::new();
        let mut offset = 27 + count;
        for &lace in lacing {
            current.extend_from_slice(&bytes[offset..offset + lace as usize]);
            offset += lace as usize;
            if lace < 255 {
                packets.push(std::mem::take(&mut current));
            }
        }
        pages.push(Page {
            flags: bytes[5],
            granule: u64::from_le_bytes(bytes[6..14].try_into().unwrap()),
            sequence: u32::from_le_bytes(bytes[18..22].try_into().unwrap()),
            open: !current.is_empty(),
            packets,
        });
        bytes = &bytes[length..];
    }
    pages
}

/// A 20 ms CELT fullband mono packet (config 31, code 0) of `len` bytes.
fn packet(len: usize, fill: u8) -> Vec<u8> {
    let mut packet = vec![fill; len];
    packet[0] = 31 << 3;
    packet
}

fn clip(lengths: &[usize]) -> VoiceClip {
    VoiceClip {
        waveform: vec![0, 64, 128, 255],
        packets: lengths
            .iter()
            .enumerate()
            .map(|(i, &len)| packet(len, i as u8))
            .collect(),
    }
}

#[test]
fn crc_matches_the_ogg_reference_value() {
    // Ogg's CRC is CRC-32/CKSUM (check value 0x765E7680) without the final
    // inversion.
    assert_eq!(ogg_crc(b"123456789"), !0x765E_7680);
    assert_eq!(ogg_crc(&[]), 0);
    assert_eq!(ogg_crc(&[0x01]), 0x04C1_1DB7);
}

#[test]
fn every_packet_comes_back_in_order_with_headers_first() {
    let lengths: Vec<usize> = (0..137).map(|i| 1 + (i * 37) % 300).collect();
    let original = clip(&lengths);
    let pages = read_pages(&to_ogg_opus(&original));

    assert_eq!(pages[0].flags, 0x02, "first page starts the stream");
    assert_eq!(pages[0].packets.len(), 1);
    let head = &pages[0].packets[0];
    assert!(head.starts_with(b"OpusHead"));
    assert_eq!(head.len(), 19);
    assert_eq!(head[9], 1, "mono");
    assert_eq!(u16::from_le_bytes([head[10], head[11]]), 0, "pre-skip");
    assert_eq!(u32::from_le_bytes(head[12..16].try_into().unwrap()), 48_000);
    assert!(pages[1].packets[0].starts_with(b"OpusTags"));

    let audio: Vec<Vec<u8>> = pages[2..].iter().flat_map(|p| p.packets.clone()).collect();
    assert_eq!(audio, original.packets);
    assert!(pages.iter().all(|p| !p.open), "no packet spans two pages");
    for (index, page) in pages.iter().enumerate() {
        assert_eq!(page.sequence, index as u32);
    }
    let last = pages.last().unwrap();
    assert_eq!(last.flags, 0x04, "last page ends the stream");
    assert_eq!(last.granule, 137 * 960);
    let mut seen = 0;
    for page in &pages[2..] {
        seen += page.packets.len() as u64 * 960;
        assert_eq!(
            page.granule, seen,
            "granule counts samples up to the page end"
        );
    }
}

#[test]
fn packets_of_255_bytes_get_a_closing_zero_lace() {
    let original = clip(&[255, 510, 1275, 1]);
    let pages = read_pages(&to_ogg_opus(&original));
    let audio: Vec<Vec<u8>> = pages[2..].iter().flat_map(|p| p.packets.clone()).collect();
    assert_eq!(audio, original.packets);
}

#[test]
fn full_pages_split_by_lacing_count() {
    // 1275-byte packets need 6 laces each, so 42 fit in one page.
    let original = clip(&[1275; 100]);
    let pages = read_pages(&to_ogg_opus(&original));
    assert!(pages[2..].iter().all(|p| p.packets.len() <= 42));
    let audio: usize = pages[2..].iter().map(|p| p.packets.len()).sum();
    assert_eq!(audio, 100);
}

#[test]
fn toc_byte_gives_the_packet_length() {
    assert_eq!(packet_samples(&[31 << 3]), Some(960)); // CELT 20 ms
    assert_eq!(packet_samples(&[16 << 3]), Some(120)); // CELT 2.5 ms
    assert_eq!(packet_samples(&[(3 << 3) | 1]), Some(5_760)); // SILK 60 ms x2
    assert_eq!(packet_samples(&[(13 << 3) | 3, 3]), Some(2_880)); // hybrid 20 ms x3
    assert_eq!(packet_samples(&[(31 << 3) | 3, 7]), None, "over 120 ms");
    assert_eq!(packet_samples(&[(31 << 3) | 3]), None, "missing count byte");
    assert_eq!(packet_samples(&[]), None);
}

#[test]
fn duration_and_waveform_for_fluxer() {
    assert_eq!(duration_seconds(&clip(&[10; 50])), 1);
    assert_eq!(duration_seconds(&clip(&[10; 51])), 2);
    assert_eq!(duration_seconds(&clip(&[])), 0);
    assert_eq!(waveform_base64(&clip(&[1])), "AECA/w==");
    assert_eq!(base64(b""), "");
    assert_eq!(base64(b"f"), "Zg==");
    assert_eq!(base64(b"fo"), "Zm8=");
    assert_eq!(base64(b"foobar"), "Zm9vYmFy");
}
