//! Pairs a Wii Remote with this PC, for the menu's "Pair a Wii Remote".
//!
//! Windows' own dialog asks for a PIN that cannot be typed: the remote's is six raw bytes, this
//! PC's Bluetooth address backwards when its red SYNC button was pressed. This answers with
//! them, then turns the remote's HID service on, so that the remotes' reader ([`super::link`])
//! finds it. Windows' Bluetooth libraries are loaded when asked for: no PC needs them to play.
//!
//! Elsewhere the system pairs a remote itself (Linux) or needs no pairing (macOS:
//! `darwin.rs`), and [`state`] is `None`.
//!
//! Ported from `runtime/wiipair.cpp` of SMG2WiiRecomp (MIT, Copyright (c) 2026 mpolizel).

use sb4_settings::Pairing;

/// How the pairing goes, or `None` where this program does not pair remotes.
pub fn state() -> Option<Pairing> {
    #[cfg(all(windows, not(test)))]
    return Some(windows::state());
    #[cfg(not(all(windows, not(test))))]
    None
}

/// Looks for a remote whose SYNC button was pressed and pairs it, on a thread of its own. With
/// `renew`, the remotes paired before that are not connected now are forgotten first: only when
/// the player asks to pair one again.
pub fn start(renew: bool) {
    #[cfg(all(windows, not(test)))]
    windows::start(renew);
    #[cfg(not(all(windows, not(test))))]
    let _ = renew;
}

/// Ends the search.
pub fn cancel() {
    #[cfg(all(windows, not(test)))]
    windows::cancel();
}

/// Whether a Bluetooth device's name is a Wii Remote's ("Nintendo RVL-CNT-01", "...-01-TR").
#[cfg_attr(not(windows), allow(dead_code))]
fn is_remote(name: &[u16]) -> bool {
    name.iter().copied().zip("Nintendo RVL-CNT".encode_utf16()).filter(|(a, b)| a == b).count() == 16
}

#[cfg(windows)]
#[cfg_attr(test, allow(dead_code))]
mod windows {
    use super::super::link::say;
    use super::{Pairing, is_remote};
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Mutex, MutexGuard};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Devices::Bluetooth::*;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, HWND};
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
    use windows_sys::core::{BOOL, GUID, w};

    /// How long a remote is looked for.
    const SEARCH: Duration = Duration::from_secs(60);
    /// How long a remote that was paired has to connect.
    const CONNECTS: Duration = Duration::from_secs(20);
    /// After this the player is told to press a button of it.
    const PRESS_AFTER: Duration = Duration::from_secs(3);
    /// The Bluetooth service of a human interface device.
    const HID: GUID = GUID::from_u128(0x00001124_0000_1000_8000_00805f9b34fb);

    struct Work {
        state: Pairing,
        running: bool,
    }

    static WORK: Mutex<Work> = Mutex::new(Work { state: Pairing::Idle, running: false });
    static STOP: AtomicBool = AtomicBool::new(false);
    /// This PC's Bluetooth address, for the PIN.
    static HOST: AtomicU64 = AtomicU64::new(0);

    fn work() -> MutexGuard<'static, Work> {
        WORK.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn set(state: Pairing) {
        work().state = state;
    }

    pub fn state() -> Pairing {
        work().state
    }

    pub fn start(renew: bool) {
        let mut now = work();
        // (One just cancelled goes on.)
        STOP.store(false, Ordering::Relaxed);
        if now.state != Pairing::Pairing {
            now.state = Pairing::Searching;
        }
        if now.running {
            return;
        }
        now.running = true;
        let started = std::thread::Builder::new().name("sb4-wii-pair".into()).spawn(move || {
            let end = search(renew);
            *work() = Work { state: end, running: false };
        });
        if started.is_err() {
            *now = Work { state: Pairing::NotFound, running: false };
        }
    }

    pub fn cancel() {
        STOP.store(true, Ordering::Relaxed);
        let mut now = work();
        if now.state != Pairing::Pairing {
            now.state = Pairing::Idle;
        }
    }

    fn stopped() -> bool {
        STOP.load(Ordering::Relaxed)
    }

    macro_rules! calls {
        ($($name:ident: fn($($arg:ty),*) -> $ret:ty;)*) => {
            /// Windows' Bluetooth calls, found by name.
            #[allow(non_snake_case)]
            #[derive(Clone, Copy)]
            struct Calls { $($name: unsafe extern "system" fn($($arg),*) -> $ret,)* }

            impl Calls {
                fn load() -> Option<Calls> {
                    // SAFETY: system libraries, loaded from the system's folder and never let go.
                    let libraries = unsafe {
                        [w!("bluetoothapis.dll"), w!("bthprops.cpl")].map(|name| LoadLibraryExW(name, null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32))
                    };
                    let find = |name: &[u8]| {
                        // SAFETY: `name` ends in a zero.
                        let found = libraries.iter().filter(|l| !l.is_null()).find_map(|&l| unsafe { GetProcAddress(l, name.as_ptr()) });
                        if found.is_none() {
                            say(format_args!("pairing: this Windows has no {}", String::from_utf8_lossy(&name[..name.len() - 1])));
                        }
                        found
                    };
                    Some(Calls { $(
                        // SAFETY: the types are those of the system's own headers.
                        $name: unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn($($arg),*) -> $ret>(find(concat!(stringify!($name), "\0").as_bytes())?) },
                    )* })
                }
            }
        };
    }
    calls! {
        BluetoothFindFirstRadio: fn(*const BLUETOOTH_FIND_RADIO_PARAMS, *mut HANDLE) -> HBLUETOOTH_RADIO_FIND;
        BluetoothFindRadioClose: fn(HBLUETOOTH_RADIO_FIND) -> BOOL;
        BluetoothGetRadioInfo: fn(HANDLE, *mut BLUETOOTH_RADIO_INFO) -> u32;
        BluetoothFindFirstDevice: fn(*const BLUETOOTH_DEVICE_SEARCH_PARAMS, *mut BLUETOOTH_DEVICE_INFO) -> HBLUETOOTH_DEVICE_FIND;
        BluetoothFindNextDevice: fn(HBLUETOOTH_DEVICE_FIND, *mut BLUETOOTH_DEVICE_INFO) -> BOOL;
        BluetoothFindDeviceClose: fn(HBLUETOOTH_DEVICE_FIND) -> BOOL;
        BluetoothGetDeviceInfo: fn(HANDLE, *mut BLUETOOTH_DEVICE_INFO) -> u32;
        BluetoothRemoveDevice: fn(*const BLUETOOTH_ADDRESS) -> u32;
        BluetoothRegisterForAuthenticationEx: fn(*const BLUETOOTH_DEVICE_INFO, *mut isize, PFN_AUTHENTICATION_CALLBACK_EX, *const c_void) -> u32;
        BluetoothUnregisterAuthentication: fn(isize) -> BOOL;
        BluetoothAuthenticateDeviceEx: fn(HWND, HANDLE, *mut BLUETOOTH_DEVICE_INFO, *const BLUETOOTH_OOB_DATA_INFO, AUTHENTICATION_REQUIREMENTS) -> u32;
        BluetoothSendAuthenticationResponseEx: fn(HANDLE, *const BLUETOOTH_AUTHENTICATE_RESPONSE) -> u32;
        BluetoothEnumerateInstalledServices: fn(HANDLE, *const BLUETOOTH_DEVICE_INFO, *mut u32, *mut GUID) -> u32;
        BluetoothSetServiceState: fn(HANDLE, *const BLUETOOTH_DEVICE_INFO, *const GUID, u32) -> u32;
    }

    /// Windows asks for the PIN, on a thread of its own.
    unsafe extern "system" fn answer(calls: *const c_void, asked: *const BLUETOOTH_AUTHENTICATION_CALLBACK_PARAMS) -> BOOL {
        // SAFETY: `calls` is the `Calls` of `pair`, which waits for the authentication to end;
        // `asked` is Windows' own. The response is plain data, for which zeros are a value.
        unsafe {
            let (calls, asked) = (&*calls.cast::<Calls>(), &*asked);
            let mut response: BLUETOOTH_AUTHENTICATE_RESPONSE = zeroed();
            response.bthAddressRemote = asked.deviceInfo.Address;
            response.authMethod = asked.authenticationMethod;
            if asked.authenticationMethod == BLUETOOTH_AUTHENTICATION_METHOD_LEGACY {
                // Least significant byte first: the address backwards.
                let mut pin: BLUETOOTH_PIN_INFO = zeroed();
                pin.pin[..6].copy_from_slice(&HOST.load(Ordering::Relaxed).to_le_bytes()[..6]);
                pin.pinLength = 6;
                response.Anonymous.pinInfo = pin;
            }
            // On a handle of its own: the authentication waits on the radio's, whose requests
            // run one at a time.
            let error = (calls.BluetoothSendAuthenticationResponseEx)(null_mut(), &response);
            say(format_args!("pairing: PIN sent ({error})"));
        }
        1
    }

    struct Radio {
        calls: Calls,
        handle: HANDLE,
    }

    impl Drop for Radio {
        fn drop(&mut self) {
            // SAFETY: opened by `Radio::open`, closed once.
            unsafe { CloseHandle(self.handle) };
        }
    }

    fn empty_device() -> BLUETOOTH_DEVICE_INFO {
        // SAFETY: plain data, for which zeros are a value.
        BLUETOOTH_DEVICE_INFO { dwSize: size_of::<BLUETOOTH_DEVICE_INFO>() as u32, ..unsafe { zeroed() } }
    }

    impl Radio {
        fn open() -> Option<Radio> {
            let calls = Calls::load()?;
            // SAFETY: as the system's headers have these calls; the sizes are the structures' own.
            unsafe {
                let mut handle: HANDLE = null_mut();
                let wanted = BLUETOOTH_FIND_RADIO_PARAMS { dwSize: size_of::<BLUETOOTH_FIND_RADIO_PARAMS>() as u32 };
                let find = (calls.BluetoothFindFirstRadio)(&wanted, &mut handle);
                if find.is_null() {
                    say(format_args!("pairing: no Bluetooth on this PC, or it is off"));
                    return None;
                }
                (calls.BluetoothFindRadioClose)(find);
                let radio = Radio { calls, handle };
                let mut info = BLUETOOTH_RADIO_INFO { dwSize: size_of::<BLUETOOTH_RADIO_INFO>() as u32, ..zeroed() };
                let error = (calls.BluetoothGetRadioInfo)(handle, &mut info);
                if error != 0 {
                    say(format_args!("pairing: the Bluetooth radio does not answer ({error})"));
                    return None;
                }
                HOST.store(info.address.Anonymous.ullLong, Ordering::Relaxed);
                Some(radio)
            }
        }

        /// The Wii Remotes Windows knows of; with `inquire`, also those that answer now, which
        /// takes some seconds.
        fn remotes(&self, inquire: bool) -> Vec<BLUETOOTH_DEVICE_INFO> {
            let search = BLUETOOTH_DEVICE_SEARCH_PARAMS {
                dwSize: size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32,
                fReturnAuthenticated: 1,
                fReturnRemembered: 1,
                fReturnUnknown: inquire as BOOL,
                fReturnConnected: inquire as BOOL,
                fIssueInquiry: inquire as BOOL,
                // Times 1.28 s.
                cTimeoutMultiplier: if inquire { 3 } else { 0 },
                hRadio: self.handle,
            };
            let mut found = Vec::new();
            let mut device = empty_device();
            // SAFETY: `device` is one the calls may fill, and the search is closed once.
            unsafe {
                let find = (self.calls.BluetoothFindFirstDevice)(&search, &mut device);
                if find.is_null() {
                    return found;
                }
                loop {
                    if is_remote(&device.szName) {
                        found.push(device);
                    }
                    if (self.calls.BluetoothFindNextDevice)(find, &mut device) == 0 {
                        break;
                    }
                }
                (self.calls.BluetoothFindDeviceClose)(find);
            }
            found
        }

        fn connected(&self, device: &BLUETOOTH_DEVICE_INFO) -> bool {
            let mut device = *device;
            // SAFETY: `device` is one Windows gave.
            unsafe { (self.calls.BluetoothGetDeviceInfo)(self.handle, &mut device) == 0 && device.fConnected != 0 }
        }

        /// Whether `device` was paired; the state says whether it connected too.
        fn pair(&self, mut device: BLUETOOTH_DEVICE_INFO) -> bool {
            set(Pairing::Pairing);
            say(format_args!("pairing: found a Wii Remote"));
            let calls = &self.calls;
            // SAFETY: `calls` outlives the registration, which is taken back here.
            unsafe {
                let mut registration = 0isize;
                let error = (calls.BluetoothRegisterForAuthenticationEx)(&device, &mut registration, Some(answer), std::ptr::from_ref(calls).cast());
                if error != 0 {
                    say(format_args!("pairing: the PIN cannot be answered ({error})"));
                }
                let error = (calls.BluetoothAuthenticateDeviceEx)(null_mut(), self.handle, &mut device, null(), MITMProtectionNotRequired);
                if registration != 0 {
                    (calls.BluetoothUnregisterAuthentication)(registration);
                }
                say(format_args!("pairing: authentication {} ({error})", if error == 0 { "done" } else { "failed" }));
                if error != 0 {
                    return false;
                }
                // This makes the remote keep the pairing, as Dolphin found.
                let mut services = 0u32;
                (calls.BluetoothEnumerateInstalledServices)(self.handle, &device, &mut services, null_mut());
                let error = (calls.BluetoothSetServiceState)(self.handle, &device, &HID, BLUETOOTH_SERVICE_ENABLE);
                say(format_args!("pairing: HID service {} ({error})", if error == 0 { "on" } else { "failed" }));
                if error != 0 {
                    return false;
                }
            }
            let since = Instant::now();
            while since.elapsed() < CONNECTS && !stopped() {
                if self.connected(&device) {
                    set(Pairing::Connected);
                    say(format_args!("pairing: connected"));
                    return true;
                }
                if since.elapsed() > PRESS_AFTER {
                    set(Pairing::Paired);
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            set(Pairing::Paired);
            true
        }
    }

    fn search(renew: bool) -> Pairing {
        let Some(radio) = Radio::open() else { return Pairing::NoBluetooth };
        let old: Vec<_> = radio.remotes(false).into_iter().filter(|d| d.fConnected == 0).collect();
        let mut known = !old.is_empty();
        if renew {
            for device in &old {
                // SAFETY: an address Windows gave.
                let error = unsafe { (radio.calls.BluetoothRemoveDevice)(&device.Address) };
                say(format_args!("pairing: an old pairing forgotten ({error})"));
            }
            known = false;
        }
        let since = Instant::now();
        while since.elapsed() < SEARCH && !stopped() {
            for device in radio.remotes(true) {
                if stopped() {
                    break;
                }
                let paired = device.fRemembered != 0 || device.fAuthenticated != 0;
                if device.fConnected != 0 && device.fAuthenticated != 0 {
                    // One of the old ones that came back; another may be what is asked for, but
                    // it is the one Windows has.
                    if old.iter().any(|o| same(o, &device)) {
                        return Pairing::Connected;
                    }
                    continue;
                }
                // One paired already is listed as just seen though it is off: there is no
                // telling whether it answered, and pairing it again starts by forgetting it.
                // That is for the player to ask (`renew`).
                if paired {
                    continue;
                }
                if radio.pair(device) {
                    return state();
                }
                set(Pairing::Again);
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        match () {
            _ if stopped() => Pairing::Idle,
            _ if known => Pairing::Known,
            _ => Pairing::NotFound,
        }
    }

    fn same(a: &BLUETOOTH_DEVICE_INFO, b: &BLUETOOTH_DEVICE_INFO) -> bool {
        // SAFETY: both views of the address are plain numbers.
        unsafe { a.Address.Anonymous.ullLong == b.Address.Anonymous.ullLong }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_wii_remotes_are_paired() {
        let name = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0; 20]).collect() };
        assert!(is_remote(&name("Nintendo RVL-CNT-01")));
        assert!(is_remote(&name("Nintendo RVL-CNT-01-TR")));
        for other in ["", "Nintendo", "Nintendo RVL-WBC-01", "Pro Controller", "Wireless Controller"] {
            assert!(!is_remote(&name(other)), "{other}");
        }
    }
}
