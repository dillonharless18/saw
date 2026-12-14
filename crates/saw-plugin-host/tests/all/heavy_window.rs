use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use saw_plugin_host::fake::{HEAVY_STATE_BYTES, HEAVY_STATE_TAKES, HEAVY_WINDOW_TAKES};
use saw_plugin_host::{Frame, Host, Reply, Request};

use crate::common::{BLOCK, loaded};

const FAKE_HEAVY: &str = "fake:heavy";
const BETWEEN_SLICES: Duration = Duration::from_millis(2);

struct Rendered {
    slices: usize,
    slowest: Duration,
}

fn rendered_while(host: &mut Host, work: impl FnOnce(&mut Host)) -> Rendered {
    let renderer = host.renderer();
    let done = AtomicBool::new(false);
    thread::scope(|scope| {
        let ended_even_by_a_panic = Done(&done);
        let rendering = scope.spawn(|| {
            let mut rendered = Rendered { slices: 0, slowest: Duration::ZERO };
            let mut out = vec![Frame::SILENCE; BLOCK];
            while !done.load(Ordering::Acquire) {
                let started = Instant::now();
                renderer.render(&[], &mut out).expect("a block within the most");
                rendered.slowest = rendered.slowest.max(started.elapsed());
                rendered.slices += 1;
                thread::sleep(BETWEEN_SLICES);
            }
            rendered
        });
        work(host);
        drop(ended_even_by_a_panic);
        rendering.join().expect("the render thread ends")
    })
}

struct Done<'a>(&'a AtomicBool);

impl Drop for Done<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

#[test]
fn opening_a_plugins_window_never_holds_up_its_render() {
    let mut host = loaded(FAKE_HEAVY);
    let rendered = rendered_while(&mut host, |host| {
        assert_eq!(host.answer(Request::OpenWindow { title: "Heavy".to_string() }), Reply::WindowOpened);
    });
    assert!(rendered.slices > 1, "only {} slices rendered", rendered.slices);
    assert!(rendered.slowest < HEAVY_WINDOW_TAKES / 4, "a slice waited {:?}", rendered.slowest);
}

#[test]
fn closing_a_step_on_a_large_state_never_holds_up_its_render() {
    let mut host = loaded(FAKE_HEAVY);
    host.answer(Request::OpenWindow { title: "Heavy".to_string() });
    let rendered = rendered_while(&mut host, |host| host.tick(Instant::now()));
    let edited = host.take_edited();
    assert_eq!(edited.iter().map(|edited| edited.state.len()).collect::<Vec<_>>(), vec![HEAVY_STATE_BYTES]);
    assert!(rendered.slices > 1, "only {} slices rendered", rendered.slices);
    assert!(rendered.slowest < HEAVY_STATE_TAKES / 4, "a slice waited {:?}", rendered.slowest);
}

#[test]
fn taking_a_state_never_holds_up_its_render() {
    let mut host = loaded(FAKE_HEAVY);
    let Reply::State { state } = host.answer(Request::GetState) else { panic!("a state") };
    let rendered = rendered_while(&mut host, |host| {
        assert_eq!(host.answer(Request::SetState { state }), Reply::StateSet);
    });
    assert!(rendered.slices > 1, "only {} slices rendered", rendered.slices);
    assert!(rendered.slowest < HEAVY_STATE_TAKES / 4, "a slice waited {:?}", rendered.slowest);
}

#[test]
fn a_state_taken_beside_the_render_is_the_one_it_then_gives() {
    let mut host = loaded(FAKE_HEAVY);
    let Reply::State { state: before } = host.answer(Request::GetState) else { panic!("a state") };
    host.answer(Request::OpenWindow { title: "Heavy".to_string() });
    assert_eq!(host.answer(Request::SetState { state: before.clone() }), Reply::StateSet);
    assert_eq!(host.answer(Request::GetState), Reply::State { state: before });
}
