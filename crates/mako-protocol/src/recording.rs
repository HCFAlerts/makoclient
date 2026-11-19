use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;

use crate::frame::MAX_DECOMPRESSED_LEN;
use crate::packet::PROTOCOL_VERSION;

pub const MAGIC: [u8; 8] = *b"MAKOREC1";
const RECORD_HEADER_LEN: usize = 8;
const FLUSH_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Debug, thiserror::Error)]
pub enum RecordingError {
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    #[error("not a Mako packet recording")]
    BadMagic,
    #[error("recording is for protocol {0}, which this build cannot replay")]
    WrongProtocol(i32),
    #[error("packet of {0} bytes is not allowed in a recording")]
    BadLength(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub time_ms: u32,
    pub payload: Vec<u8>,
}

pub struct Recorder {
    start: Instant,
    path: PathBuf,
    tx: Option<Sender<Record>>,
    worker: Option<JoinHandle<()>>,
}

impl Recorder {
    pub fn create(path: &Path) -> Result<Self, RecordingError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut out = BufWriter::new(File::create(path)?);
        out.write_all(&MAGIC)?;
        let mut encoder = ZlibEncoder::new(out, Compression::fast());
        encoder.write_all(&PROTOCOL_VERSION.to_le_bytes())?;
        encoder.flush()?;
        let (tx, rx) = mpsc::channel::<Record>();
        let worker = std::thread::Builder::new()
            .name("mako-net-record".into())
            .spawn(move || write_loop(encoder, rx))?;
        Ok(Self {
            start: Instant::now(),
            path: path.to_path_buf(),
            tx: Some(tx),
            worker: Some(worker),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn record(&self, payload: &[u8]) {
        if payload.is_empty() || payload.len() > MAX_DECOMPRESSED_LEN {
            return;
        }
        let time_ms = u32::try_from(self.start.elapsed().as_millis()).unwrap_or(u32::MAX);
        if let Some(tx) = &self.tx {
            let _ = tx.send(Record {
                time_ms,
                payload: payload.to_vec(),
            });
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.tx = None;
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn write_loop(mut encoder: ZlibEncoder<BufWriter<File>>, rx: mpsc::Receiver<Record>) {
    let mut dirty = false;
    loop {
        match rx.recv_timeout(FLUSH_INTERVAL) {
            Ok(message) => {
                if write_record(&mut encoder, &message).is_err() {
                    return;
                }
                dirty = true;
            }
            Err(RecvTimeoutError::Timeout) => {
                if dirty {
                    if encoder.flush().is_err() {
                        return;
                    }
                    dirty = false;
                }
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    if let Ok(mut out) = encoder.finish() {
        let _ = out.flush();
    }
}

pub fn write_record<W: Write>(out: &mut W, message: &Record) -> Result<(), RecordingError> {
    let (time_ms, payload) = (message.time_ms, &message.payload);
    if payload.is_empty() || payload.len() > MAX_DECOMPRESSED_LEN {
        return Err(RecordingError::BadLength(payload.len()));
    }
    out.write_all(&time_ms.to_le_bytes())?;
    out.write_all(&(payload.len() as u32).to_le_bytes())?;
    out.write_all(payload)?;
    Ok(())
}

pub struct RecordingReader<R: Read> {
    input: ZlibDecoder<R>,
}

impl<R: Read> RecordingReader<R> {
    pub fn new(mut input: R) -> Result<Self, RecordingError> {
        let mut magic = [0u8; MAGIC.len()];
        input
            .read_exact(&mut magic)
            .map_err(|_| RecordingError::BadMagic)?;
        if magic != MAGIC {
            return Err(RecordingError::BadMagic);
        }
        let mut input = ZlibDecoder::new(input);
        let mut protocol = [0u8; 4];
        input
            .read_exact(&mut protocol)
            .map_err(|_| RecordingError::BadMagic)?;
        let protocol = i32::from_le_bytes(protocol);
        if protocol != PROTOCOL_VERSION {
            return Err(RecordingError::WrongProtocol(protocol));
        }
        Ok(Self { input })
    }

    pub fn next_record(&mut self) -> Result<Option<Record>, RecordingError> {
        let mut header = [0u8; RECORD_HEADER_LEN];
        match read_full(&mut self.input, &mut header)? {
            0 => return Ok(None),
            n if n < RECORD_HEADER_LEN => return Ok(None),
            _ => {}
        }
        let time_ms = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
        let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        if len == 0 || len > MAX_DECOMPRESSED_LEN {
            return Err(RecordingError::BadLength(len));
        }
        let mut payload = Vec::new();
        let read = (&mut self.input).take(len as u64).read_to_end(&mut payload);
        match read {
            Ok(n) if n == len => Ok(Some(Record { time_ms, payload })),
            Ok(_) => Ok(None),
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
            Err(e) => Err(e.into()),
        }
    }
}

fn read_full<R: Read>(input: &mut R, buf: &mut [u8]) -> Result<usize, RecordingError> {
    let mut filled = 0;
    while filled < buf.len() {
        match input.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => break,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(filled)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mako-rec-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn read_all(path: &Path) -> Vec<Record> {
        let mut reader = RecordingReader::new(File::open(path).unwrap()).unwrap();
        let mut records = Vec::new();
        while let Some(record) = reader.next_record().unwrap() {
            records.push(record);
        }
        records
    }

    fn encode(records: &[Record]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&PROTOCOL_VERSION.to_le_bytes()).unwrap();
        for record in records {
            write_record(&mut encoder, record).unwrap();
        }
        let mut file = MAGIC.to_vec();
        file.extend(encoder.finish().unwrap());
        file
    }

    fn sample() -> Vec<Record> {
        vec![
            Record {
                time_ms: 0,
                payload: vec![0x01, 1, 2, 3],
            },
            Record {
                time_ms: 50,
                payload: vec![0x21; 70_000],
            },
            Record {
                time_ms: 51,
                payload: vec![0x00],
            },
        ]
    }

    #[test]
    fn records_round_trip_through_the_writer_thread() {
        let dir = scratch("roundtrip");
        let path = dir.join("nested").join("a.makorec");
        let recorder = Recorder::create(&path).unwrap();
        assert_eq!(recorder.path(), path);
        for record in sample() {
            recorder.record(&record.payload);
        }
        recorder.record(&[]);
        drop(recorder);
        let records = read_all(&path);
        assert_eq!(records.len(), 3);
        for (got, want) in records.iter().zip(sample()) {
            assert_eq!(got.payload, want.payload);
        }
        assert!(records.windows(2).all(|w| w[0].time_ms <= w[1].time_ms));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn encoded_records_read_back_exactly() {
        let bytes = encode(&sample());
        let mut reader = RecordingReader::new(&bytes[..]).unwrap();
        for want in sample() {
            assert_eq!(reader.next_record().unwrap(), Some(want));
        }
        assert_eq!(reader.next_record().unwrap(), None);
    }

    #[test]
    fn a_cut_off_file_ends_cleanly() {
        let bytes = encode(&sample());
        for cut in [bytes.len() - 1, bytes.len() / 2, MAGIC.len() + 8] {
            let Ok(mut reader) = RecordingReader::new(&bytes[..cut]) else {
                continue;
            };
            let mut count = 0;
            while let Ok(Some(_)) = reader.next_record() {
                count += 1;
            }
            assert!(count <= 3);
        }
    }

    #[test]
    fn foreign_and_hostile_files_are_refused() {
        assert!(matches!(
            RecordingReader::new(&b"nope"[..]),
            Err(RecordingError::BadMagic)
        ));
        assert!(matches!(
            RecordingReader::new(&b"NOTMAKO!rest"[..]),
            Err(RecordingError::BadMagic)
        ));

        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(&1i32.to_le_bytes()).unwrap();
        let mut wrong = MAGIC.to_vec();
        wrong.extend(encoder.finish().unwrap());
        assert!(matches!(
            RecordingReader::new(&wrong[..]),
            Err(RecordingError::WrongProtocol(1))
        ));

        for len in [0u32, u32::MAX, MAX_DECOMPRESSED_LEN as u32 + 1] {
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
            encoder.write_all(&PROTOCOL_VERSION.to_le_bytes()).unwrap();
            encoder.write_all(&0u32.to_le_bytes()).unwrap();
            encoder.write_all(&len.to_le_bytes()).unwrap();
            let mut file = MAGIC.to_vec();
            file.extend(encoder.finish().unwrap());
            let mut reader = RecordingReader::new(&file[..]).unwrap();
            assert!(matches!(
                reader.next_record(),
                Err(RecordingError::BadLength(_))
            ));
        }
    }

    #[test]
    fn writing_an_empty_or_huge_packet_is_refused() {
        let mut sink = Vec::new();
        let empty = Record {
            time_ms: 0,
            payload: Vec::new(),
        };
        assert!(write_record(&mut sink, &empty).is_err());
        let huge = Record {
            time_ms: 0,
            payload: vec![0; MAX_DECOMPRESSED_LEN + 1],
        };
        assert!(write_record(&mut sink, &huge).is_err());
        assert!(sink.is_empty());
    }
}
