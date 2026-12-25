use crate::rt;
use std::cell::{Cell, RefCell};
use std::ops::Add;
use std::time::Duration;
thread_local! {
    static CLOCK: Cell<u64> = const { Cell::new(0) };
    pub static STEP: Cell<u64> = const { Cell::new(1) };
    static SPAWNS: Cell<u32> = const { Cell::new(0) };
    pub static FAIL: Cell<u32> = const { Cell::new(0) };
    pub static IN_PLACE: Cell<u64> = const { Cell::new(0) };
    static HANDLES: RefCell<Vec<rt::thread::JoinHandle<()>>> = const { RefCell::new(Vec::new()) };
}
pub fn start(fail: u32, step: u64) { CLOCK.set(0); STEP.set(step); SPAWNS.set(0); FAIL.set(fail); }
/// Waits for every thread the queue started.
pub fn join_all() { while let Some(h) = HANDLES.with(|h| h.borrow_mut().pop()) { h.join().unwrap(); } }
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Instant(u64);
impl Instant { pub fn now() -> Self { CLOCK.set(CLOCK.get() + STEP.get()); Instant(CLOCK.get()) } }
impl Add<Duration> for Instant { type Output = Self; fn add(self, d: Duration) -> Self { Instant(self.0 + d.as_micros() as u64) } }
thread_local! { static LATER: RefCell<Vec<Box<dyn FnOnce()>>> = const { RefCell::new(Vec::new()) }; }
/// `catch_unwind`, and then what the panic freed.
pub fn caught<R>(f: std::panic::AssertUnwindSafe<impl FnOnce() -> R>) -> std::thread::Result<R> { let r = std::panic::catch_unwind(f); for later in LATER.with(|l| std::mem::take(&mut *l.borrow_mut())) { later() } r }
/// Starts a thread, or not when the plan says so.
pub struct Builder(rt::thread::Builder);
impl Builder {
    pub fn new() -> Self { Self(rt::thread::Builder::new()) }
    pub fn name(self, n: String) -> Self { Self(self.0.name(n)) }
    pub fn spawn<F: FnOnce() + 'static + Send>(self, f: F) -> std::io::Result<()> {
        let n = SPAWNS.get(); SPAWNS.set(n + 1);
        if FAIL.get() >> n & 1 == 1 { IN_PLACE.set(IN_PLACE.get() + 1); return Err(std::io::ErrorKind::WouldBlock.into()); }
        let h = self.0.spawn(f)?;
        HANDLES.with(|v| v.borrow_mut().push(h)); Ok(())
    }
}
pub mod oneshot {
    use crate::rt::sync::{Arc, Mutex, MutexGuard};
    use std::{future::Future, pin::Pin, sync::PoisonError, task::{Context, Poll, Waker}};
    struct Slot<T> { value: Option<T>, waker: Option<Waker>, closed: bool, gone: bool }
    type Shared<T> = Arc<Mutex<Slot<T>>>;
    fn lock<T>(s: &Shared<T>) -> MutexGuard<'_, Slot<T>> { s.lock().unwrap_or_else(PoisonError::into_inner) }
    pub struct Sender<T: 'static>(Option<Shared<T>>);
    pub struct Receiver<T>(Shared<T>);
    #[derive(Debug)] pub struct RecvError;
    pub fn channel<T: 'static>() -> (Sender<T>, Receiver<T>) { let s = Arc::new(Mutex::new(Slot { value: None, waker: None, closed: false, gone: false })); (Sender(Some(s.clone())), Receiver(s)) }
    impl<T: 'static> Sender<T> {
        pub fn is_closed(&self) -> bool { lock(self.0.as_ref().unwrap()).closed }
        pub fn send(mut self, t: T) -> Result<(), T> {
            let a = self.0.take().unwrap(); let mut s = lock(&a);
            if s.closed { return Err(t) } s.value = Some(t); let w = s.waker.take(); drop(s);
            if let Some(w) = w { w.wake() } Ok(())
        }
    }
    fn gone<T>(a: Shared<T>) { let mut s = lock(&a); s.gone = true; let w = s.waker.take(); drop(s); if let Some(w) = w { w.wake() } }
    // While a panic unwinds, the model must not switch threads (all of them share one OS thread and
    // its panic count): the sender is freed as soon as `caught` has caught the panic.
    impl<T: 'static> Drop for Sender<T> { fn drop(&mut self) { if let Some(a) = self.0.take() { if std::thread::panicking() { super::LATER.with(|l| l.borrow_mut().push(Box::new(move || gone(a)))) } else { gone(a) } } } }
    impl<T> Drop for Receiver<T> { fn drop(&mut self) { let mut s = lock(&self.0); s.closed = true; let v = s.value.take(); drop(s); drop(v) } }
    impl<T> Future for Receiver<T> { type Output = Result<T, RecvError>; fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut s = lock(&self.0);
        if let Some(v) = s.value.take() { return Poll::Ready(Ok(v)) } if s.gone { return Poll::Ready(Err(RecvError)) }
        s.waker = Some(cx.waker().clone()); Poll::Pending } }
}
