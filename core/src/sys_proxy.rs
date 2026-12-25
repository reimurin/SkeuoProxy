/// System proxy integration for jailbroken iOS 6 (via SCPreferences helper in `shim/ios6_sysproxy.c`).

#[cfg(target_os = "ios")]
extern "C" {
    fn sp_sys_proxy_enable(host: *const i8, port: i32) -> i32;
    fn sp_sys_proxy_disable() -> i32;
}

pub fn enable_http_proxy(host: &str, port: u16) -> Result<(), String> {
    #[cfg(target_os = "ios")]
    {
        let c_host = std::ffi::CString::new(host).map_err(|_| "invalid proxy host")?;
        let rc = unsafe { sp_sys_proxy_enable(c_host.as_ptr(), port as i32) };
        if rc != 0 {
            return Err(format!("SCPreferences enable failed (rc={})", rc));
        }
        return Ok(());
    }
    #[cfg(not(target_os = "ios"))]
    {
        let _ = (host, port);
        Ok(())
    }
}

pub fn disable_system_proxy() -> Result<(), String> {
    #[cfg(target_os = "ios")]
    {
        let rc = unsafe { sp_sys_proxy_disable() };
        if rc != 0 {
            return Err(format!("SCPreferences disable failed (rc={})", rc));
        }
        return Ok(());
    }
    #[cfg(not(target_os = "ios"))]
    {
        Ok(())
    }
}
