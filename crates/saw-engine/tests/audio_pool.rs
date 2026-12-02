use std::io::Cursor;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread::{self, ThreadId};
use std::time::Duration;

use hound::{SampleFormat, WavSpec, WavWriter};
use saw_engine::{AudioId, AudioPool, ReadError, Stereo};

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

#[test]
fn a_file_is_read_on_a_thread_of_its_own_and_the_caller_does_not_wait_for_it() {
    let pool = AudioPool::new(DEVICE_RATE);
    let (opened_on, read_on) = mpsc::channel::<ThreadId>();
    let (let_it_finish, finish) = mpsc::channel::<()>();

    let reading = pool.read_from(AudioId::new("take"), move || {
        opened_on.send(thread::current().id()).unwrap();
        finish.recv().unwrap();
        Ok(Cursor::new(wav_bytes(DEVICE_RATE, 100)))
    });
    let reader = read_on.recv_timeout(LONG_ENOUGH).unwrap();
    let_it_finish.send(()).unwrap();

    assert_ne!(reader, thread::current().id());
    assert_eq!(reading.finished().unwrap().frames().len(), 100);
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
