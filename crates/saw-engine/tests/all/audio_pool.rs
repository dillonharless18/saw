use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread::{self, ThreadId};
use std::time::Duration;

use hound::{SampleFormat, WavSpec, WavWriter};
use saw_engine::{AudioId, AudioPool, FRAMES_A_PEAK, ReadError, Stereo};

const DEVICE_RATE: u32 = 48_000;
const CD_RATE: u32 = 44_100;
const LONG_ENOUGH: Duration = Duration::from_secs(5);

fn wav_bytes(rate: u32, frames: usize) -> Vec<u8> {
    let spec = WavSpec { channels: 2, sample_rate: rate, bits_per_sample: 16, sample_format: SampleFormat::Int };
    let mut file = Cursor::new(Vec::new());
    let mut writer = WavWriter::new(&mut file, spec).unwrap();
    for _ in 0..frames {
        writer.write_sample(16_384i16).unwrap();
        writer.write_sample(-16_384i16).unwrap();
    }
    writer.finalize().unwrap();
    file.into_inner()
}

fn on_disk(name: &str, bytes: &[u8]) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

struct HeldUpUntilLetGo {
    bytes: Cursor<Vec<u8>>,
    let_go: mpsc::Receiver<()>,
    read_on: mpsc::Sender<ThreadId>,
}

impl Read for HeldUpUntilLetGo {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let _ = self.read_on.send(thread::current().id());
        self.let_go.recv_timeout(LONG_ENOUGH).map_err(|_| std::io::Error::other("the caller waited for the read"))?;
        self.bytes.read(into)
    }
}

#[test]
fn a_file_is_opened_and_decoded_on_a_thread_of_its_own_and_the_caller_does_not_wait_for_it() {
    let pool = AudioPool::new(DEVICE_RATE);
    let (opened_on, opened) = mpsc::channel::<ThreadId>();
    let (read_on, read) = mpsc::channel::<ThreadId>();
    let (let_go, held_up) = mpsc::channel::<()>();

    let reading = pool.read_from(AudioId::new("take"), move || {
        opened_on.send(thread::current().id()).unwrap();
        Ok(HeldUpUntilLetGo { bytes: Cursor::new(wav_bytes(CD_RATE, 100)), let_go: held_up, read_on })
    });
    let caller_was_back_before_the_read_finished = read.recv_timeout(LONG_ENOUGH).is_ok();
    while let_go.send(()).is_ok() && read.recv_timeout(Duration::from_millis(100)).is_ok() {}
    let held = reading.finished();

    assert!(caller_was_back_before_the_read_finished);
    assert_ne!(opened.recv().unwrap(), thread::current().id());
    assert!(read.try_iter().all(|on| on != thread::current().id()));
    assert_eq!(held.unwrap().frames().len(), 109);
}

#[test]
fn a_reader_thread_that_panics_is_refused_and_nothing_is_held_for_it() {
    let pool = AudioPool::new(DEVICE_RATE);

    let refused = pool.read_from(AudioId::new("take"), || -> std::io::Result<Cursor<Vec<u8>>> { panic!("the disk went away") }).finished();

    assert!(refused.is_err());
    assert!(pool.buffer(&AudioId::new("take")).is_none());
}

#[test]
fn the_pool_answers_for_what_it_holds_while_another_file_is_still_being_read() {
    let pool = AudioPool::new(DEVICE_RATE);
    pool.read_from(AudioId::new("held"), || Ok(Cursor::new(wav_bytes(DEVICE_RATE, 10)))).finished().unwrap();
    let (started, has_started) = mpsc::channel::<()>();
    let (let_it_finish, finish) = mpsc::channel::<()>();
    let slow = pool.read_from(AudioId::new("slow"), move || {
        started.send(()).unwrap();
        finish.recv().unwrap();
        Ok(Cursor::new(wav_bytes(DEVICE_RATE, 10)))
    });
    has_started.recv_timeout(LONG_ENOUGH).unwrap();

    let asking = pool.clone();
    let (answered, answer) = mpsc::channel();
    thread::spawn(move || answered.send(asking.buffer(&AudioId::new("held")).map(|b| b.frames().len())).unwrap());

    assert_eq!(answer.recv_timeout(LONG_ENOUGH), Ok(Some(10)));
    assert!(pool.buffer(&AudioId::new("slow")).is_none());
    let_it_finish.send(()).unwrap();
    slow.finished().unwrap();
    assert!(pool.buffer(&AudioId::new("slow")).is_some());
}

#[test]
fn a_44_1_khz_wav_on_disk_is_held_at_the_device_rate_with_the_length_of_the_same_time() {
    let pool = AudioPool::new(DEVICE_RATE);
    let path = on_disk("a-second-at-44-1.wav", &wav_bytes(CD_RATE, 44_100));

    let read = pool.read(AudioId::new("a second"), path).finished().unwrap();
    let held = pool.buffer(&AudioId::new("a second")).unwrap();

    assert_eq!(held.frames().len(), 48_000);
    assert!(held.is(&read));
    let middle = held.frames()[24_000];
    assert!((middle.left - 0.5).abs() < 1e-3 && (middle.right + 0.5).abs() < 1e-3, "{middle:?}");
}

#[test]
fn a_missing_file_cannot_be_opened_and_nothing_is_held_for_it() {
    let pool = AudioPool::new(DEVICE_RATE);
    let missing = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("no-such-file.wav");

    let refused = pool.read(AudioId::new("gone"), missing).finished();

    assert!(matches!(refused, Err(ReadError::CannotOpen(_))), "{refused:?}");
    assert!(pool.buffer(&AudioId::new("gone")).is_none());
}

#[test]
fn a_file_that_is_not_audio_is_refused_and_nothing_is_held_for_it() {
    let pool = AudioPool::new(DEVICE_RATE);
    let path = on_disk("not-audio.wav", b"just some text");

    let refused = pool.read(AudioId::new("text"), path).finished();

    assert!(matches!(refused, Err(ReadError::CannotDecode(_))), "{refused:?}");
    assert!(pool.buffer(&AudioId::new("text")).is_none());
}

#[test]
fn reading_an_id_the_pool_already_holds_hands_back_the_very_same_buffer_without_opening_anything() {
    let pool = AudioPool::new(DEVICE_RATE);
    let first = pool.read_from(AudioId::new("take"), || Ok(Cursor::new(wav_bytes(DEVICE_RATE, 10)))).finished().unwrap();

    let again = pool.read_from(AudioId::new("take"), || -> std::io::Result<Cursor<Vec<u8>>> { panic!("opened again") }).finished().unwrap();

    assert!(again.is(&first));
}

#[test]
fn two_reads_of_one_id_at_once_leave_one_buffer_held_and_hand_back_that_one() {
    let pool = AudioPool::new(DEVICE_RATE);
    let (let_them_finish, finish) = mpsc::channel::<()>();
    let finish = std::sync::Arc::new(std::sync::Mutex::new(finish));
    let (started, have_started) = mpsc::channel::<()>();
    let readings: Vec<_> = (0..2)
        .map(|_| {
            let (finish, started) = (finish.clone(), started.clone());
            pool.read_from(AudioId::new("take"), move || {
                started.send(()).unwrap();
                finish.lock().unwrap().recv().unwrap();
                Ok(Cursor::new(wav_bytes(DEVICE_RATE, 10)))
            })
        })
        .collect();
    for _ in 0..2 {
        have_started.recv_timeout(LONG_ENOUGH).unwrap();
    }
    for _ in 0..2 {
        let_them_finish.send(()).unwrap();
    }

    let handed_back: Vec<_> = readings.into_iter().map(|r| r.finished().unwrap()).collect();
    let held = pool.buffer(&AudioId::new("take")).unwrap();

    assert!(handed_back.iter().all(|buffer| buffer.is(&held)));
}

#[test]
fn a_reading_let_go_of_unwatched_still_puts_its_audio_in_the_pool() {
    let pool = AudioPool::new(DEVICE_RATE);
    let (done, is_done) = mpsc::channel::<()>();

    drop(pool.read_from(AudioId::new("take"), move || {
        let _done = done;
        Ok(Cursor::new(wav_bytes(DEVICE_RATE, 10)))
    }));
    let _ = is_done.recv_timeout(LONG_ENOUGH);
    let held = (0..500).find_map(|_| pool.buffer(&AudioId::new("take")).or_else(|| {
        thread::sleep(Duration::from_millis(10));
        None
    }));

    assert_eq!(held.map(|b| b.frames().to_vec()), Some(vec![Stereo { left: 0.5, right: -0.5 }; 10]));
}

#[test]
fn a_file_whose_header_names_a_rate_outside_what_is_read_is_refused_as_not_decodable_and_nothing_is_held() {
    const FAR_BELOW: u32 = 1_000;
    const BELOW_THE_LOWEST: u32 = 7_999;
    const ABOVE_THE_HIGHEST: u32 = 768_001;
    const FAR_ABOVE: u32 = 10_000_019;
    for rate in [1, FAR_BELOW, BELOW_THE_LOWEST, ABOVE_THE_HIGHEST, FAR_ABOVE] {
        let pool = AudioPool::new(DEVICE_RATE);

        let refused = pool.read_from(AudioId::new("take"), move || Ok(Cursor::new(wav_bytes(rate, 1)))).finished();

        assert!(matches!(refused, Err(ReadError::CannotDecode(_))), "{rate}: {refused:?}");
        assert!(pool.buffer(&AudioId::new("take")).is_none(), "{rate}");
    }
}

#[test]
fn a_file_at_the_lowest_or_the_highest_rate_read_is_read() {
    for rate in [8_000, 768_000] {
        let pool = AudioPool::new(DEVICE_RATE);

        let read = pool.read_from(AudioId::new("take"), move || Ok(Cursor::new(wav_bytes(rate, 1_000)))).finished();

        assert!(read.is_ok(), "{rate}: {read:?}");
    }
}

fn held_at_the_device_rate(pool: &AudioPool, name: &str, frames: usize) {
    pool.read_from(AudioId::new(name), move || Ok(Cursor::new(wav_bytes(DEVICE_RATE, frames)))).finished().unwrap();
}

#[test]
fn a_held_files_peaks_cover_it_a_peak_for_each_stretch_of_frames_at_the_level_it_reaches_either_way() {
    let pool = AudioPool::new(DEVICE_RATE);
    held_at_the_device_rate(&pool, "take", 2 * FRAMES_A_PEAK + 1);

    let peaks = pool.peaks(&AudioId::new("take")).unwrap();

    assert_eq!(peaks.peaks.len(), 3);
    assert!(peaks.peaks.iter().all(|peak| peak.low == -0.5 && peak.high == 0.5), "{:?}", peaks.peaks);
    assert_eq!(peaks.peaks_a_second, f64::from(DEVICE_RATE) / FRAMES_A_PEAK as f64);
}

#[test]
fn a_files_peaks_are_worked_out_once_and_the_same_peaks_are_handed_back_after() {
    let pool = AudioPool::new(DEVICE_RATE);
    held_at_the_device_rate(&pool, "take", 1_000);

    let first = pool.peaks(&AudioId::new("take")).unwrap();
    let again = pool.clone().peaks(&AudioId::new("take")).unwrap();

    assert!(std::sync::Arc::ptr_eq(&first.peaks, &again.peaks));
}

#[test]
fn a_file_the_pool_does_not_hold_has_no_peaks() {
    assert!(AudioPool::new(DEVICE_RATE).peaks(&AudioId::new("never read")).is_none());
}
