/// Cross-platform OS CSPRNG without pulling `getrandom` (which probes iOS 10+ symbols).
/// - On iOS 6+: calls `arc4random_buf` (available since iOS 2.0).
/// - On Linux / others: reads `/dev/urandom`.

#[cfg(target_os = "ios")]
extern "C" {
    fn arc4random_buf(buf: *mut u8, nbytes: usize);
}

pub fn fill_random(dest: &mut [u8]) -> Result<(), String> {
    #[cfg(target_os = "ios")]
    unsafe {
        arc4random_buf(dest.as_mut_ptr(), dest.len());
        return Ok(());
    }

    #[cfg(not(target_os = "ios"))]
    {
        use std::fs::File;
        use std::io::Read;
        let mut f = File::open("/dev/urandom").map_err(|e| format!("open /dev/urandom: {}", e))?;
        f.read_exact(dest).map_err(|e| format!("read /dev/urandom: {}", e))
    }
}
