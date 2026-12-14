//! The host supplies its existing T0 lease, Echo checks its local allocation independently.
use super::*;
use crate::runtime::Inbox;
use astral_sentinel::admission::RESERVE;

/// Byte floors are exclusive. Owner settings may raise either AERO floor.
#[derive(Clone, Copy, Debug, Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StorageBudget {
    pub policy: Policy,
    pub c_free_bytes: u64,
    pub d_free_bytes: u64,
    pub volume_free_bytes: u64,
    /// SQLite writer page-cache target. Readers retain their independent 2 MiB target.
    pub writer_cache_kib: u32,
    pub queue_bytes: usize,
    pub queue_items: usize,
    pub commit_frames: usize,
}
impl Default for StorageBudget {
    fn default() -> Self {
        Self {
            policy: Policy::default(),
            c_free_bytes: RESERVE,
            d_free_bytes: RESERVE,
            volume_free_bytes: if cfg!(windows) { RESERVE } else { 2 << 30 },
            writer_cache_kib: 2048,
            queue_bytes: 16 << 20,
            queue_items: 32,
            commit_frames: 8,
        }
    }
}

impl StorageBudget {
    pub fn validate(&self) -> Result<()> {
        self.policy.check()?;
        if self.c_free_bytes < RESERVE
            || self.d_free_bytes < RESERVE
            || self.volume_free_bytes == 0
            || !(512..=16384).contains(&self.writer_cache_kib)
        {
            return Err(Fault::Invalid);
        }
        self.inbox().map(|_| ())
    }
    pub fn inbox(&self) -> Result<Inbox> {
        Inbox::new(self.queue_items, self.queue_bytes)?.grouped(self.commit_frames)
    }

    /// Test an AERO snapshot in C, D, target order, including any outstanding
    /// reservations in the host-provided available byte counts.
    pub fn check_windows(&self, free: [u64; 3]) -> Result<()> {
        self.validate()?;
        for (available, floor) in free.into_iter().zip([
            self.c_free_bytes,
            self.d_free_bytes,
            self.volume_free_bytes.max(RESERVE),
        ]) {
            check_floor(available, self.policy.reservation(), floor)?;
        }
        Ok(())
    }
    pub fn open(
        self,
        path: &Path,
        lease: impl Fn(u64) -> Result<()> + Send + 'static,
    ) -> Result<Store> {
        self.validate()?;
        if !path.is_absolute() {
            return Err(Fault::Invalid);
        }
        let policy = self.policy;
        let parent = path.parent().ok_or(Fault::Invalid)?.to_owned();
        let admit = move |extra| {
            lease(extra)?;
            self.room(&parent)
        };
        admit(policy.reservation())?;
        if path.metadata().is_ok_and(|m| m.len() > policy.mib * MIB) {
            return Err(Fault::Exhausted);
        }
        let store = Store::init(Connection::open(path).map_err(db)?, policy, Box::new(admit))?;
        store
            .conn
            .pragma_update(None, "cache_size", -i64::from(self.writer_cache_kib))
            .map_err(db)?;
        Ok(store)
    }
    #[cfg(windows)]
    fn room(&self, parent: &Path) -> Result<()> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
        let mut free = [0u64; 3];
        for (root, out) in [Path::new("C:\\"), Path::new("D:\\"), parent]
            .into_iter()
            .zip(&mut free)
        {
            let wide: Vec<u16> = root.as_os_str().encode_wide().chain([0]).collect();
            // SAFETY: NUL-terminated path, writable output, optional outputs null.
            if unsafe {
                GetDiskFreeSpaceExW(
                    wide.as_ptr(),
                    out,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            } == 0
            {
                return Err(Fault::Unavailable);
            }
        }
        self.check_windows(free)
    }

    #[cfg(target_os = "linux")]
    fn room(&self, parent: &Path) -> Result<()> {
        use std::os::unix::ffi::OsStrExt;
        let dir =
            std::ffi::CString::new(parent.as_os_str().as_bytes()).map_err(|_| Fault::Invalid)?;
        let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
        // SAFETY: valid C string and sufficient storage. Read the result only on success.
        let stat = unsafe {
            if libc::statvfs(dir.as_ptr(), stat.as_mut_ptr()) != 0 {
                return Err(Fault::Unavailable);
            }
            stat.assume_init()
        };
        let available = u128::from(stat.f_bavail) * u128::from(stat.f_frsize);
        check_floor(
            available.min(u64::MAX as u128) as u64,
            self.policy.reservation(),
            self.volume_free_bytes,
        )
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    fn room(&self, _: &Path) -> Result<()> {
        Err(Fault::Unsupported)
    }
}

fn check_floor(free: u64, extra: u64, floor: u64) -> Result<()> {
    if free.saturating_sub(extra) <= floor {
        Err(Fault::Exhausted)
    } else {
        Ok(())
    }
}
