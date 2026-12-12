//! Decoding of the client's gateway frames.
//!
//! The client compresses every frame as one flushed block of a single zstd
//! stream per connection, so one decoder lives as long as the connection.

use zstd::stream::raw::{Decoder, InBuffer, Operation, OutBuffer};

/// The client never sends a larger frame.
pub const MAX_FRAME_BYTES: usize = 8 * 1024 * 1024;

pub struct Inflate {
    decoder: Decoder<'static>,
}

impl Inflate {
    pub fn new() -> std::io::Result<Self> {
        Ok(Self {
            decoder: Decoder::new()?,
        })
    }

    /// The text carried by one binary frame. An empty string means the block
    /// held no complete text yet.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<String, String> {
        let mut input = InBuffer::around(bytes);
        let mut text = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let mut output = OutBuffer::around(&mut chunk[..]);
            self.decoder
                .run(&mut input, &mut output)
                .map_err(|error| error.to_string())?;
            let written = output.pos();
            text.extend_from_slice(&chunk[..written]);
            if text.len() > MAX_FRAME_BYTES {
                return Err("frame is larger than 8 MiB".into());
            }
            if input.pos() >= bytes.len() && written < chunk.len() {
                break;
            }
        }
        String::from_utf8(text).map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zstd::stream::raw::Encoder;

    fn flushed_block(encoder: &mut Encoder<'static>, text: &str) -> Vec<u8> {
        let mut out = Vec::new();
        let mut chunk = vec![0u8; 64 * 1024];
        let mut input = InBuffer::around(text.as_bytes());
        while input.pos() < text.len() {
            let mut output = OutBuffer::around(&mut chunk[..]);
            encoder.run(&mut input, &mut output).unwrap();
            let written = output.pos();
            out.extend_from_slice(&chunk[..written]);
        }
        loop {
            let mut output = OutBuffer::around(&mut chunk[..]);
            let left = encoder.flush(&mut output).unwrap();
            let written = output.pos();
            out.extend_from_slice(&chunk[..written]);
            if left == 0 {
                break;
            }
        }
        out
    }

    #[test]
    fn frames_of_one_stream_decode_one_by_one() {
        let mut encoder = Encoder::new(3).unwrap();
        let mut inflate = Inflate::new().unwrap();
        let first = flushed_block(&mut encoder, r#"{"op":2,"d":{"token":"t"}}"#);
        let second = flushed_block(&mut encoder, r#"{"op":1,"d":7}"#);
        assert_eq!(
            inflate.feed(&first).unwrap(),
            r#"{"op":2,"d":{"token":"t"}}"#
        );
        assert_eq!(inflate.feed(&second).unwrap(), r#"{"op":1,"d":7}"#);
    }

    #[test]
    fn a_frame_larger_than_the_chunk_decodes_whole() {
        let mut encoder = Encoder::new(3).unwrap();
        let mut inflate = Inflate::new().unwrap();
        let long: String = (0..200_000)
            .map(|n| char::from(b'a' + (n % 23) as u8))
            .collect();
        let block = flushed_block(&mut encoder, &long);
        assert_eq!(inflate.feed(&block).unwrap(), long);
    }

    #[test]
    fn bytes_that_are_not_zstd_are_refused() {
        let mut inflate = Inflate::new().unwrap();
        assert!(inflate.feed(b"plainly not compressed").is_err());
    }
}
