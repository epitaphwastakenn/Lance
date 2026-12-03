use anyhow::{Context, Result};
use lance_ipc::time::nowHns;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, INFINITE, SetWaitableTimer, TIMER_ALL_ACCESS, WaitForSingleObject};
use windows::core::PCWSTR;

struct Timer(HANDLE);

unsafe impl Send for Timer {}

impl Drop for Timer {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub(crate) struct Pacer {
    timer: Timer,
    fps: i128,
    periodHns: i64,
    startHns: i64,
    tick: i64,
    started: bool,
    pub lateTicks: u64,
}

impl Pacer {
    pub fn new(fps: u32) -> Result<Self> {
        let fps = fps.clamp(1, 1000);
        let handle = unsafe { CreateWaitableTimerExW(None, PCWSTR::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0) }.context("CreateWaitableTimerExW(HIGH_RESOLUTION)")?;
        Ok(Self { timer: Timer(handle), fps: fps as i128, periodHns: 10_000_000 / fps as i64, startHns: 0, tick: 0, started: false, lateTicks: 0 })
    }

    pub fn periodHns(&self) -> i64 {
        self.periodHns
    }

    fn tickHns(&self, tick: i64) -> i64 {
        self.startHns + (tick as i128 * 10_000_000 / self.fps) as i64
    }

    fn sleepUntil(&self, targetHns: i64) {
        let now = nowHns();
        if targetHns <= now {
            return;
        }
        let due = -(targetHns - now);
        unsafe {
            if SetWaitableTimer(self.timer.0, &due, 0, None, None, false).is_ok() {
                WaitForSingleObject(self.timer.0, INFINITE);
            } else {
                std::thread::sleep(std::time::Duration::from_nanos((targetHns - now) as u64 * 100));
            }
        }
    }

    pub fn wait(&mut self) -> i64 {
        if !self.started {
            self.started = true;
            self.startHns = nowHns();
            self.tick = 0;
            return self.startHns;
        }
        self.tick += 1;
        let target = self.tickHns(self.tick);
        let now = nowHns();
        if now < target {
            self.sleepUntil(target);
            return target;
        }
        if now - target > self.periodHns {
            let latest = ((now - self.startHns) as i128 * self.fps / 10_000_000) as i64;
            if latest > self.tick {
                self.lateTicks += (latest - self.tick) as u64;
                self.tick = latest;
            }
        }
        self.tickHns(self.tick)
    }
}
