//! Keeps the plug-in within the memory the computer has. Rust ends the whole program, and
//! After Effects with it, when a memory request is refused. So each frame sets aside what it
//! needs before it starts, and is refused cleanly if it cannot.
use std::{alloc::{GlobalAlloc, Layout, System}, sync::{Condvar, Mutex, MutexGuard}, time::Duration};

/// Memory for all frames under way together. One frame may always run, however large.
const TOGETHER: u64 = 3 << 30;
/// Left free for After Effects and everything else.
const SPARE: usize = 1 << 29;
const BLOCK: usize = 16 << 20;
const BLOCK_LAYOUT: Layout = match Layout::from_size_align(BLOCK, 16) { Ok(l) => l, Err(_) => panic!() };

/// Memory set aside in blocks. A fixed list, since the allocator itself uses it.
struct Pool { blocks: [usize; 1024], n: usize }
static POOL: Mutex<Pool> = Mutex::new(Pool { blocks: [0; 1024], n: 0 });
fn pool() -> MutexGuard<'static, Pool> { POOL.lock().unwrap_or_else(|e| e.into_inner()) }
impl Pool {
    fn add(&mut self) -> bool {
        if self.n == self.blocks.len() { return false }
        let p = unsafe { System.alloc(BLOCK_LAYOUT) }; if p.is_null() { return false }
        self.blocks[self.n] = p as usize; self.n += 1; true
    }
    fn release(&mut self, count: usize) -> usize {
        let count = count.min(self.n);
        for _ in 0..count { self.n -= 1; unsafe { System.dealloc(self.blocks[self.n] as *mut u8, BLOCK_LAYOUT) } }
        count
    }
}

/// The system's memory, with large requests met out of what was set aside. Should one still be
/// refused it takes more from there, then keeps asking for 20 seconds while other frames finish.
pub struct Patient;
fn patient(size: usize, get: impl Fn() -> *mut u8) -> *mut u8 {
    if size >= BLOCK / 4 { pool().release(size.div_ceil(BLOCK)); }
    let mut p = get(); let mut waits = 0;
    while p.is_null() && waits < 400 {
        if pool().release(size.div_ceil(BLOCK)) == 0 { waits += 1; std::thread::sleep(Duration::from_millis(50)) }
        p = get();
    }
    p
}
unsafe impl GlobalAlloc for Patient {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { patient(l.size(), || unsafe { System.alloc(l) }) }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 { patient(l.size(), || unsafe { System.alloc_zeroed(l) }) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { patient(n, || unsafe { System.realloc(p, l, n) }) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { unsafe { System.dealloc(p, l) } }
}
#[global_allocator]
static MEMORY: Patient = Patient;

/// (bytes promised, frames under way)
static USED: Mutex<(u64, u32)> = Mutex::new((0, 0));
static FREED: Condvar = Condvar::new();

/// Sets the memory aside, or changes nothing and says no.
fn set_aside(need: u64) -> bool {
    let mut p = pool(); let before = p.n;
    for _ in 0..need.div_ceil(BLOCK as u64) { if !p.add() { let extra = p.n - before; p.release(extra); return false } }
    let spare = unsafe { System.alloc(Layout::from_size_align_unchecked(SPARE, 16)) };
    if spare.is_null() { let extra = p.n - before; p.release(extra); return false }
    unsafe { System.dealloc(spare, Layout::from_size_align_unchecked(SPARE, 16)) }
    true
}

/// Room for one frame, given back when dropped.
pub struct Room(u64);
impl Room {
    /// Waits for other frames to finish if need be. `None` means the computer is out of memory.
    /// Never ask After Effects for another layer while holding one: that layer may need a turn too.
    pub fn take(need: u64) -> Option<Self> { Self::take_from(need, 60, set_aside) }
    fn take_from(need: u64, patience: u32, set_aside: impl Fn(u64) -> bool) -> Option<Self> {
        let mut u = USED.lock().unwrap_or_else(|e| e.into_inner());
        // Other programs come and go, so give them 15 seconds before giving up.
        let mut tries = 0;
        loop {
            if u.1 == 0 || u.0 + need <= TOGETHER {
                if set_aside(need) { break }
                if u.1 == 0 { tries += 1; if tries > patience { return None } }
            }
            u = FREED.wait_timeout(u, Duration::from_millis(250)).unwrap_or_else(|e| e.into_inner()).0;
        }
        u.0 += need; u.1 += 1;
        Some(Self(need))
    }
}
impl Drop for Room {
    fn drop(&mut self) {
        let mut u = USED.lock().unwrap_or_else(|e| e.into_inner()); u.0 -= self.0; u.1 -= 1;
        // Keep only what the frames still under way might need.
        let keep = if u.1 == 0 { 0 } else { u.0.div_ceil(BLOCK as u64) as usize + u.1 as usize };
        let mut p = pool(); let extra = p.n.saturating_sub(keep); p.release(extra); drop(p);
        FREED.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_take_turns_and_are_refused_when_full() {
        assert!(Room::take_from(1 << 20, 2, |_| false).is_none());
        assert_eq!(*USED.lock().unwrap(), (0, 0));
        let most = std::sync::atomic::AtomicU64::new(0);
        std::thread::scope(|s| for _ in 0..12 { s.spawn(|| {
            let _r = Room::take_from(TOGETHER / 3, 2, |_| true).unwrap();
            most.fetch_max(USED.lock().unwrap().0, std::sync::atomic::Ordering::SeqCst); std::thread::sleep(Duration::from_millis(20));
        }); });
        assert_eq!(most.into_inner(), TOGETHER); assert_eq!(*USED.lock().unwrap(), (0, 0));
        drop(Room::take_from(TOGETHER * 5, 2, |_| true).unwrap());

        // What is set aside is used by large requests and handed back at the end.
        let r = Room::take((BLOCK * 6) as u64).unwrap(); assert_eq!(pool().n, 6);
        let v = vec![1u8; BLOCK * 2]; assert_eq!(pool().n, 4);
        // A refused request falls back on it at once.
        let asked = std::cell::Cell::new(0); let mut spot = 0u8; let spot: *mut u8 = &mut spot;
        assert_eq!(patient(100, || { asked.set(asked.get() + 1); if asked.get() == 3 { spot } else { std::ptr::null_mut() } }), spot);
        assert_eq!(pool().n, 2);
        drop(r); assert_eq!(pool().n, 0); drop(v);
    }
}
