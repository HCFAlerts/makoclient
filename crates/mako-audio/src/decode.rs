use std::io::Cursor;

use lewton::inside_ogg::OggStreamReader;

pub const MAX_SAMPLE_VALUES: usize = 1 << 24;
const MIN_RATE: u32 = 4_000;
const MAX_RATE: u32 = 192_000;

#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    #[error("vorbis: {0}")]
    Vorbis(#[from] lewton::VorbisError),
    #[error("unsupported audio: {0}")]
    Unsupported(&'static str),
}

#[derive(Debug, Clone)]
pub struct Sample {
    pub rate: u32,
    pub channels: u8,
    pub data: Vec<i16>,
}

impl Sample {
    pub fn frames(&self) -> usize {
        self.data.len() / usize::from(self.channels)
    }
}

fn check_format(channels: u8, rate: u32) -> Result<(), DecodeError> {
    if !(1..=2).contains(&channels) {
        return Err(DecodeError::Unsupported("only mono and stereo"));
    }
    if !(MIN_RATE..=MAX_RATE).contains(&rate) {
        return Err(DecodeError::Unsupported("sample rate out of range"));
    }
    Ok(())
}

pub fn decode(bytes: &[u8]) -> Result<Sample, DecodeError> {
    let mut reader = OggStreamReader::new(Cursor::new(bytes))?;
    let channels = reader.ident_hdr.audio_channels;
    let rate = reader.ident_hdr.audio_sample_rate;
    check_format(channels, rate)?;
    let mut data = Vec::new();
    while let Some(packet) = reader.read_dec_packet_itl()? {
        if data.len() + packet.len() > MAX_SAMPLE_VALUES {
            return Err(DecodeError::Unsupported("sound is too long"));
        }
        data.extend_from_slice(&packet);
    }
    Ok(Sample {
        rate,
        channels,
        data,
    })
}

pub struct OggStream {
    reader: OggStreamReader<Cursor<Vec<u8>>>,
    pub rate: u32,
    pub channels: u8,
}

impl OggStream {
    pub fn open(bytes: Vec<u8>) -> Result<Self, DecodeError> {
        let reader = OggStreamReader::new(Cursor::new(bytes))?;
        let channels = reader.ident_hdr.audio_channels;
        let rate = reader.ident_hdr.audio_sample_rate;
        check_format(channels, rate)?;
        Ok(Self {
            reader,
            rate,
            channels,
        })
    }

    pub fn next_packet(&mut self) -> Result<Option<Vec<i16>>, DecodeError> {
        Ok(self.reader.read_dec_packet_itl()?)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const MONO: &[u8] = include_bytes!("../tests/fixtures/sine-mono.ogg");
    const STEREO: &[u8] = include_bytes!("../tests/fixtures/sine-stereo.ogg");

    #[test]
    fn decodes_mono_fixture() {
        let sample = decode(MONO).unwrap();
        assert_eq!((sample.rate, sample.channels), (22_050, 1));
        let expected = 11_025usize;
        assert!(sample.frames().abs_diff(expected) < 2_048);
        let peak = sample.data.iter().map(|v| v.unsigned_abs()).max().unwrap();
        assert!(peak > 4_000, "peak {peak}");
    }

    #[test]
    fn decodes_stereo_fixture_interleaved() {
        let sample = decode(STEREO).unwrap();
        assert_eq!((sample.rate, sample.channels), (44_100, 2));
        assert_eq!(sample.data.len() % 2, 0);
        assert!(sample.frames().abs_diff(13_230) < 2_048);
    }

    #[test]
    fn streams_the_same_samples() {
        let whole = decode(STEREO).unwrap();
        let mut stream = OggStream::open(STEREO.to_vec()).unwrap();
        let mut joined = Vec::new();
        while let Some(packet) = stream.next_packet().unwrap() {
            joined.extend(packet);
        }
        assert_eq!(joined, whole.data);
    }

    #[test]
    fn rejects_garbage_and_truncated_files() {
        assert!(decode(b"not ogg at all").is_err());
        assert!(decode(&[]).is_err());
        assert!(decode(&MONO[..60]).is_err());
        assert!(OggStream::open(vec![1, 2, 3]).is_err());
    }
}
