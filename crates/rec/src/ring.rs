//! The replay buffer: one-second pieces, numbered as ffmpeg makes them and
//! kept in memory. Written to a disk they would wear it for as long as a
//! game runs, tens of gigabytes an evening, for clips nobody asked for. Only
//! the pieces of a clip that is saved are written down, to be joined.
//!
//! ffmpeg sends what it records down one pipe. Cut into pieces by ffmpeg
//! itself, MPEG-TS keeps one running clock through them, and each piece
//! begins in a way nothing else in it does. MP4 (for AV1, which MPEG-TS
//! cannot hold) would start its clock over with every piece, and a clip
//! joined from those would hitch every second: that is one long recording,
//! cut here between its one-second fragments, and put together again as one.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

/// How long ffmpeg makes each piece.
pub const PIECE_SECS: u32 = 1;
/// Pieces kept beyond the buffer: the one being written, and room for a
/// save to wait for it without the oldest piece being deleted meanwhile.
pub const SPARE: usize = 3;

/// What the pieces are made of. MPEG-TS needs no finishing, so a piece is
/// whole even if ffmpeg is killed while writing it; it cannot hold AV1,
/// which goes into fragmented MP4, as safe to cut off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    MpegTs,
    FragmentedMp4,
}

impl Container {
    pub fn extension(self) -> &'static str {
        match self {
            Self::MpegTs => "ts",
            Self::FragmentedMp4 => "mp4",
        }
    }
}

pub fn piece_name(index: u64, container: Container) -> String {
    format!("piece_{index:09}.{}", container.extension())
}

/// The number in a piece's file name, whichever container it is.
pub fn parse_index(name: &str) -> Option<u64> {
    let (stem, ext) = name.strip_prefix("piece_")?.split_once('.')?;
    (matches!(ext, "ts" | "mp4") && !stem.is_empty() && stem.bytes().all(|b| b.is_ascii_digit())).then(|| stem.parse().ok())?
}

/// The pieces of a clip: those up to and including `last`, reaching back
/// `secs` seconds. `indices` are in rising order.
pub fn covering(indices: &[u64], last: u64, secs: u32) -> &[u64] {
    let end = indices.partition_point(|&i| i <= last);
    let want = secs.div_ceil(PIECE_SECS) as usize;
    &indices[end.saturating_sub(want)..end]
}

/// One second of the recording, as ffmpeg made it.
#[derive(Clone, Debug)]
pub struct Piece {
    pub index: u64,
    pub bytes: Arc<Vec<u8>>,
    /// What one ffmpeg's MP4 begins with, without which its fragments
    /// cannot be read. Nothing for MPEG-TS.
    head: Arc<Vec<u8>>,
}

#[derive(Default)]
struct Kept {
    done: VecDeque<Piece>,
    /// The piece being made.
    open: Option<(u64, Vec<u8>)>,
    next: u64,
    /// The bytes in `done`.
    size: u64,
    /// Raised when the ring starts over: what an ffmpeg from before then
    /// still sends is not taken in.
    era: u64,
}

/// The pieces of the last seconds, in memory.
pub struct Ring {
    kept: Mutex<Kept>,
    pieces: usize,
    most: u64,
}

impl Ring {
    /// For `buffer_secs` seconds, in `most` bytes: when they take more, the
    /// buffer is shorter.
    pub fn new(buffer_secs: u32, most: u64) -> Arc<Self> {
        Arc::new(Self { kept: Mutex::default(), pieces: (buffer_secs / PIECE_SECS) as usize + SPARE, most })
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// The numbers of the pieces, in rising order; the last may be one that
    /// is still being made.
    pub fn indices(&self) -> Vec<u64> {
        let kept = self.kept();
        kept.done.iter().map(|piece| piece.index).chain(kept.open.as_ref().map(|(index, _)| *index)).collect()
    }

    /// The pieces with these numbers that are finished and hold something.
    pub fn pieces(&self, indices: &[u64]) -> Vec<Piece> {
        self.kept().done.iter().filter(|piece| indices.binary_search(&piece.index).is_ok() && !piece.bytes.is_empty()).cloned().collect()
    }

    /// The number the next piece gets: those made before a restart stay in
    /// front of those made after it.
    pub fn next(&self) -> u64 {
        self.kept().next
    }

    /// Start over: nothing recorded until now is part of a clip any more.
    pub fn clear(&self) {
        let mut kept = self.kept();
        kept.done.clear();
        kept.open = None;
        kept.size = 0;
        kept.era += 1;
    }

    /// Take in what an ffmpeg sends from now on.
    pub fn feed(self: &Arc<Self>, container: Container) -> Feed {
        let era = self.kept().era;
        Feed { ring: self.clone(), era, container, held: Vec::new(), box_left: 0, kind: Kind::Other, head: Arc::default() }
    }

    /// Finish the piece being made, and let go of those too old to keep.
    fn finish(&self, kept: &mut Kept, head: &Arc<Vec<u8>>) {
        let Some((index, mut bytes)) = kept.open.take() else { return };
        if bytes.capacity() > bytes.len() + bytes.len() / 4 {
            bytes.shrink_to_fit();
        }
        kept.size += bytes.len() as u64;
        kept.done.push_back(Piece { index, bytes: Arc::new(bytes), head: head.clone() });
        while kept.done.len() > self.pieces || (kept.size > self.most && kept.done.len() > 1) {
            let Some(old) = kept.done.pop_front() else { break };
            kept.size -= old.bytes.len() as u64;
        }
    }
}

const TS_PACKET: usize = 188;

/// What an MP4 box is, as far as it matters here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// What the file begins with: `ftyp` and `moov`.
    Head,
    /// What a fragment holds.
    Fragment,
    /// The picture and sound of a fragment: with it the fragment is whole.
    Media,
    Other,
}

/// Cuts what one ffmpeg sends into pieces. When it is dropped the last one
/// is finished: of MPEG-TS a piece is good however far it got, of MP4 only
/// a whole fragment is.
pub struct Feed {
    ring: Arc<Ring>,
    era: u64,
    container: Container,
    /// The start of a packet or of a box's head, until the rest is here.
    held: Vec<u8>,
    /// How much of the MP4 box being read is still to come, and what it is.
    box_left: u64,
    kind: Kind,
    head: Arc<Vec<u8>>,
}

/// Whether a piece begins with this packet of MPEG-TS: the description of
/// the service, which comes first, marked as following on nothing. Only the
/// first one of a piece is marked so (`initial_discontinuity`).
fn begins_piece(packet: &[u8]) -> bool {
    let pid = u16::from(packet[1] & 0x1F) << 8 | u16::from(packet[2]);
    pid == 0x11 && packet[3] & 0x20 != 0 && packet[4] > 0 && packet[5] & 0x80 != 0
}

impl Feed {
    /// Take in the next bytes, cut anywhere.
    pub fn take(&mut self, bytes: &[u8]) {
        let ring = self.ring.clone();
        let mut kept = ring.kept();
        if kept.era != self.era {
            return;
        }
        match self.container {
            Container::MpegTs => self.take_ts(&mut kept, bytes),
            Container::FragmentedMp4 => self.take_mp4(&mut kept, bytes),
        }
    }

    fn take_ts(&mut self, kept: &mut Kept, mut bytes: &[u8]) {
        if !self.held.is_empty() {
            let wanted = (TS_PACKET - self.held.len()).min(bytes.len());
            self.held.extend_from_slice(&bytes[..wanted]);
            bytes = &bytes[wanted..];
            if self.held.len() < TS_PACKET {
                return;
            }
            let packet = std::mem::take(&mut self.held);
            self.add_packet(kept, &packet);
        }
        let (packets, rest) = bytes.as_chunks::<TS_PACKET>();
        for packet in packets {
            self.add_packet(kept, packet);
        }
        self.held.extend_from_slice(rest);
    }

    fn take_mp4(&mut self, kept: &mut Kept, mut bytes: &[u8]) {
        while !bytes.is_empty() {
            if self.box_left > 0 {
                let now = self.box_left.min(bytes.len() as u64) as usize;
                self.add_box(kept, &bytes[..now]);
                self.box_left -= now as u64;
                self.end_box(kept);
                bytes = &bytes[now..];
                continue;
            }
            // A box's head: its size and kind, and a longer size where the
            // first says 1.
            let long = self.held.len() >= 8 && self.held[..4] == [0, 0, 0, 1];
            let head = if long { 16 } else { 8 };
            let now = (head - self.held.len()).min(bytes.len());
            self.held.extend_from_slice(&bytes[..now]);
            bytes = &bytes[now..];
            if self.held.len() < head || (head == 8 && self.held[..4] == [0, 0, 0, 1]) {
                continue;
            }
            let head = std::mem::take(&mut self.held);
            let size = head[if long { 8..16 } else { 0..4 }].iter().fold(0u64, |size, &byte| size << 8 | u64::from(byte));
            self.box_left = size.saturating_sub(head.len() as u64);
            self.kind = match &head[4..8] {
                b"ftyp" | b"moov" => Kind::Head,
                b"moof" => Kind::Fragment,
                b"mdat" => Kind::Media,
                _ => Kind::Other,
            };
            self.add_box(kept, &head);
            self.end_box(kept);
        }
    }

    fn add_packet(&self, kept: &mut Kept, packet: &[u8]) {
        if begins_piece(packet) {
            self.ring.finish(kept, &self.head);
            begin(kept);
        }
        if let Some((_, open)) = kept.open.as_mut() {
            open.extend_from_slice(packet);
        }
    }

    fn add_box(&mut self, kept: &mut Kept, bytes: &[u8]) {
        match self.kind {
            Kind::Head => Arc::make_mut(&mut self.head).extend_from_slice(bytes),
            Kind::Fragment | Kind::Media => {
                if kept.open.is_none() {
                    begin(kept);
                }
                if let Some((_, open)) = kept.open.as_mut() {
                    open.extend_from_slice(bytes);
                }
            }
            Kind::Other => {}
        }
    }

    /// A fragment comes when its second is over, so the next piece is being
    /// made from the moment one is here.
    fn end_box(&self, kept: &mut Kept) {
        if self.box_left == 0 && self.kind == Kind::Media {
            self.ring.finish(kept, &self.head);
            begin(kept);
        }
    }
}

/// Begin the next piece.
fn begin(kept: &mut Kept) {
    // One second is much like the last: room for it is taken once.
    let room = kept.done.back().map_or(0, |piece| piece.bytes.len() + piece.bytes.len() / 8);
    kept.open = Some((kept.next, Vec::with_capacity(room)));
    kept.next += 1;
}

impl Drop for Feed {
    fn drop(&mut self) {
        let mut kept = self.ring.kept();
        if kept.era != self.era {
            return;
        }
        match self.container {
            Container::MpegTs => self.ring.finish(&mut kept, &self.head),
            // What there is of it cannot be read, and it never was a piece.
            Container::FragmentedMp4 => {
                if let Some((index, _)) = kept.open.take() {
                    kept.next = index;
                }
            }
        }
    }
}

/// Write the pieces of a clip into `dir`, for ffmpeg to join. They are
/// there for as long as that takes, and Windows is told so: it then keeps
/// them in memory where it can.
pub fn write_down(pieces: &[Piece], dir: &Path, container: Container) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    let create = |index| {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // FILE_ATTRIBUTE_TEMPORARY
            options.attributes(0x100);
        }
        options.open(dir.join(piece_name(index, container)))
    };
    let runs: Vec<&[Piece]> = match container {
        Container::MpegTs => pieces.chunks(1).collect(),
        // The fragments one ffmpeg made are one file again.
        Container::FragmentedMp4 => pieces.chunk_by(|a, b| Arc::ptr_eq(&a.head, &b.head)).collect(),
    };
    for run in &runs {
        let mut file = create(run[0].index)?;
        file.write_all(&run[0].head)?;
        for piece in *run {
            file.write_all(&piece.bytes)?;
        }
    }
    let files: Vec<(u64, usize)> = runs.iter().map(|run| (run[0].index, run.len())).collect();
    std::fs::write(dir.join(LIST_NAME), concat_list(&files, container))
}

/// The numbers of the pieces written down in `dir`, in rising order.
pub fn on_disk(dir: &Path) -> Vec<u64> {
    let mut found: Vec<u64> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| parse_index(&entry.file_name().to_string_lossy()))
        .collect();
    found.sort_unstable();
    found
}

/// A ring nobody has written to for this long belongs to no running recorder.
pub const FORGOTTEN_AFTER: std::time::Duration = std::time::Duration::from_secs(120);

/// The folders in `rings` other than `mine` that no recorder is writing to
/// any more. Versions before 1.0 kept the whole buffer there, a piece every
/// second; now there is one only while a clip is being saved. Untouched for
/// two minutes, it was left behind when its recorder was ended.
pub fn forgotten(rings: &Path, mine: &Path, now: std::time::SystemTime) -> Vec<std::path::PathBuf> {
    let last_written = |dir: &Path| {
        let inside = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| e.metadata().ok()?.modified().ok());
        inside.chain(std::fs::metadata(dir).ok().and_then(|m| m.modified().ok())).max()
    };
    std::fs::read_dir(rings)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|dir| dir.is_dir() && dir != mine)
        .filter(|dir| last_written(dir).is_some_and(|at| now.duration_since(at).is_ok_and(|idle| idle > FORGOTTEN_AFTER)))
        .collect()
}

/// Delete every piece (and joining list) in `dir`.
pub fn clear(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if parse_index(&name).is_some() || name == LIST_NAME {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// The name of the list ffmpeg joins a clip from, kept beside the pieces.
pub const LIST_NAME: &str = "clip.txt";

/// The list of files for ffmpeg's concat reader: the number of each one's
/// first piece and how many it holds. The names are relative to the list
/// itself, so nothing about the folder's own name (a user name with an
/// apostrophe in it, say) has to be quoted.
pub fn concat_list(files: &[(u64, usize)], container: Container) -> String {
    let mut list = String::new();
    for &(first, count) in files {
        list.push_str(&format!("file '{}'\n", piece_name(first, container)));
        // Cut out of a longer recording, an MP4 says it is as long as that
        // was until then, and what follows would come that much too late.
        // Its first fragment may be a frame or two over a second.
        if container == Container::FragmentedMp4 {
            list.push_str(&format!("duration {:.1}\n", (count as u32 * PIECE_SECS) as f64 + 0.1));
        }
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piece_names_go_both_ways() {
        assert_eq!(piece_name(42, Container::MpegTs), "piece_000000042.ts");
        assert_eq!(parse_index("piece_000000042.ts"), Some(42));
        assert_eq!(parse_index("piece_1234567890.mp4"), Some(1234567890));
        for other in ["clip.txt", "piece_.ts", "piece_12.txt", "piece_1x.ts", "Replay_2026.mp4", "piece_12"] {
            assert_eq!(parse_index(other), None, "{other}");
        }
    }

    #[test]
    fn a_clip_is_the_last_seconds_before_the_piece_being_written() {
        let all: Vec<u64> = (100..170).collect();
        // Piece 169 is still open: the clip ends with 168.
        let clip = covering(&all, 168, 60);
        assert_eq!((clip.first(), clip.last(), clip.len()), (Some(&109), Some(&168), 60));
        // Early on there is less than a buffer's worth.
        assert_eq!(covering(&all[..5], 103, 60), [100, 101, 102, 103]);
        assert_eq!(covering(&all, 99, 60), [] as [u64; 0]);
        assert_eq!(covering(&[], 5, 60), [] as [u64; 0]);
    }

    /// A piece as ffmpeg makes it: `size` packets, or that many bytes of picture.
    fn piece(container: Container, size: usize, mark: u8) -> Vec<u8> {
        match container {
            Container::MpegTs => {
                let mut bytes = Vec::new();
                for n in 0..size {
                    let mut packet = [mark; TS_PACKET];
                    // The service's description comes again within a piece, unmarked.
                    packet[..6].copy_from_slice(&[0x47, 0x40, if n % 5 == 0 { 0x11 } else { 0 }, 0x30, 1, if n == 0 { 0x80 } else { 0 }]);
                    bytes.extend(packet);
                }
                bytes
            }
            Container::FragmentedMp4 => {
                let mut bytes = b"\0\0\0\x08moof".to_vec();
                // The second kind of head, with the long size.
                bytes.extend(b"\0\0\0\x01mdat");
                bytes.extend((size as u64 + 16).to_be_bytes());
                // Words in the picture that only look like a box.
                bytes.extend(b"\0\0\0\x0cmoof".iter().copied().chain(std::iter::repeat(mark)).take(size));
                bytes
            }
        }
    }

    /// What one ffmpeg sends before the first piece.
    fn head(container: Container) -> &'static [u8] {
        if container == Container::MpegTs { b"" } else { b"\0\0\0\x0cftypiso5\0\0\0\x08moov" }
    }

    #[test]
    fn what_ffmpeg_sends_is_cut_back_into_its_pieces() {
        for container in [Container::MpegTs, Container::FragmentedMp4] {
            let made: Vec<Vec<u8>> = (0..5).map(|n| piece(container, 11 + n, n as u8)).collect();
            for step in [1, 7, 187, 188, 189, 1000, 100_000] {
                let ring = Ring::new(10, u64::MAX);
                let mut feed = ring.feed(container);
                for bytes in [head(container), &made.concat()].concat().chunks(step) {
                    feed.take(bytes);
                }
                // A fragment is whole when it comes, so the sixth is being made.
                let making = if container == Container::MpegTs { 4 } else { 5 };
                assert_eq!(ring.indices(), (0..=making).collect::<Vec<_>>());
                assert_eq!(ring.pieces(&[making - 1, making]).len(), 1, "the one being made is not ready");
                drop(feed);
                let kept: Vec<Vec<u8>> = ring.pieces(&ring.indices()).iter().map(|p| p.bytes.to_vec()).collect();
                assert_eq!(kept, made, "{container:?} in steps of {step}");
                assert!(ring.pieces(&[0, 4]).iter().all(|piece| *piece.head == head(container)));
                assert_eq!(ring.next(), 5);
            }
        }
    }

    #[test]
    fn the_ring_keeps_the_buffer_and_a_few_more_in_the_memory_it_may_use() {
        let container = Container::FragmentedMp4;
        let size = piece(container, 1000, 0).len() as u64;
        let fill = |ring: &Arc<Ring>, count: usize| {
            let mut feed = ring.feed(container);
            feed.take(head(container));
            (0..count).for_each(|_| feed.take(&piece(container, 1000, 0)));
        };
        let ring = Ring::new(60, u64::MAX);
        fill(&ring, 70);
        assert_eq!(ring.indices(), (7..70).collect::<Vec<_>>());
        // Whatever is taken from it stays whole when the ring moves on.
        let held = ring.pieces(&[7, 8]);
        fill(&ring, 70);
        assert_eq!((held.len(), ring.indices().len(), ring.next()), (2, 63, 140));
        assert!(held.iter().all(|p| p.bytes.len() as u64 == size));
        // Little memory: a shorter buffer.
        let small = Ring::new(60, size * 10 + 1);
        fill(&small, 70);
        assert_eq!(small.indices(), (60..70).collect::<Vec<_>>());
    }

    #[test]
    fn a_ring_that_starts_over_takes_nothing_from_before() {
        let (container, ring) = (Container::MpegTs, Ring::new(10, u64::MAX));
        let mut old = ring.feed(container);
        old.take(&piece(container, 3, 1));
        ring.clear();
        old.take(&piece(container, 3, 1));
        drop(old);
        assert!(ring.indices().is_empty());
        let mut new = ring.feed(container);
        new.take(&piece(container, 3, 2));
        drop(new);
        assert_eq!(ring.indices(), [1], "the numbering goes on");
    }

    #[test]
    fn the_pieces_of_a_clip_are_written_down_with_their_list() {
        let (dir, ring) = (tempfile::tempdir().unwrap(), Ring::new(10, u64::MAX));
        let mut feed = ring.feed(Container::MpegTs);
        (0..3).for_each(|n| feed.take(&piece(Container::MpegTs, 2, n)));
        drop(feed);
        let at = dir.path().join("join");
        write_down(&ring.pieces(&[1, 2]), &at, Container::MpegTs).unwrap();
        assert_eq!(on_disk(&at), [1, 2]);
        assert_eq!(std::fs::read(at.join("piece_000000002.ts")).unwrap(), piece(Container::MpegTs, 2, 2));
        assert_eq!(std::fs::read_to_string(at.join(LIST_NAME)).unwrap(), concat_list(&[(1, 1), (2, 1)], Container::MpegTs));
    }

    #[test]
    fn what_one_ffmpeg_made_of_an_mp4_is_one_file_again() {
        let (dir, ring) = (tempfile::tempdir().unwrap(), Ring::new(10, u64::MAX));
        let container = Container::FragmentedMp4;
        for _ in 0..2 {
            let mut feed = ring.feed(container);
            feed.take(head(container));
            (0..3).for_each(|n| feed.take(&piece(container, 20, n)));
            // Ended in the middle of a fragment, which is then no piece.
            feed.take(&piece(container, 20, 9)[..30]);
        }
        assert_eq!(ring.indices(), [0, 1, 2, 3, 4, 5]);
        write_down(&ring.pieces(&[1, 2, 3, 4, 5]), dir.path(), container).unwrap();
        assert_eq!(on_disk(dir.path()), [1, 3]);
        let first = [head(container), &piece(container, 20, 1), &piece(container, 20, 2)].concat();
        assert_eq!(std::fs::read(dir.path().join("piece_000000001.mp4")).unwrap(), first);
        assert_eq!(
            std::fs::read_to_string(dir.path().join(LIST_NAME)).unwrap(),
            "file 'piece_000000001.mp4'\nduration 2.1\nfile 'piece_000000003.mp4'\nduration 3.1\n"
        );
    }

    #[test]
    fn the_folder_is_read_and_cleared() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["piece_000000002.ts", "piece_000000010.ts", "piece_000000001.ts", "clip.txt", "keep.me"] {
            std::fs::write(dir.path().join(name), b"x").unwrap();
        }
        assert_eq!(on_disk(dir.path()), [1, 2, 10]);
        clear(dir.path());
        assert!(on_disk(dir.path()).is_empty());
        assert!(dir.path().join("keep.me").exists(), "only its own files are deleted");
        assert!(!dir.path().join("clip.txt").exists());
        assert!(on_disk(&dir.path().join("missing")).is_empty());
    }

    #[test]
    fn the_joining_list_names_the_pieces_in_order() {
        assert_eq!(concat_list(&[(9, 1), (10, 1)], Container::MpegTs), "file 'piece_000000009.ts'\nfile 'piece_000000010.ts'\n");
        assert_eq!(concat_list(&[], Container::MpegTs), "");
    }

    #[test]
    fn only_rings_long_untouched_are_cleared_away() {
        let dir = tempfile::tempdir().unwrap();
        let (mine, other) = (dir.path().join("100"), dir.path().join("200"));
        std::fs::create_dir_all(&mine).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("piece"), b"x").unwrap();
        let now = std::time::SystemTime::now();
        assert!(forgotten(dir.path(), &mine, now).is_empty(), "one written to just now is someone's");
        let later = now + FORGOTTEN_AFTER + std::time::Duration::from_secs(5);
        assert_eq!(forgotten(dir.path(), &mine, later), [other], "never this run's own");
        assert!(forgotten(&dir.path().join("none"), &mine, later).is_empty());
    }
}
