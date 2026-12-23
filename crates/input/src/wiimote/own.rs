//! Finding, reading and sending to a Wii Remote on Windows with the system's own calls, as
//! Dolphin does (its `WiimoteReal/IOWin.cpp`).
//!
//! SDL fills every report it sends on Windows up to the device's longest (22 bytes for a
//! remote), which is what Windows' HID driver wants of most devices. A remote takes a report
//! at its own length (two bytes for its lights, three for what to report, seven for a read).
//! Dolphin 5.0's notes say of Windows 7, which sent the filled-up report on: "all bytes of the
//! largest report are sent, which results in an error on the Wiimote", and that from Windows 8
//! on a report can be sent at its own length; the table in jloehr's Wiimote-HIDAPI (2015) has
//! the filled-up report failing with Windows' own Bluetooth on Windows 8.1 and 10 too, and
//! working with Toshiba's. Nothing newer was found either way. So each report is sent here
//! with one `WriteFile` of exactly the report, its number first, through a handle opened as
//! Dolphin opens its own today, and the remote's reports are read through the same handle.
//! Sending through SDL is the second try, where this does not get a remote read.
//!
//! The remotes are found in the system's list of input devices, which names each device's
//! maker, product and path without opening anything. (That list is this port's choice: Dolphin
//! goes through the HID devices that are present, and names remotes by their Bluetooth names.
//! It has not been seen to name a real remote here, so the thread asks SDL's list now and then
//! while this one names none: see `link.rs`.)
//!
//! Dolphin notes of its own list that Windows keeps a remote that has gone listed for a while,
//! and opens it: only sending to it tells (the send fails, [`not_there`]). The remote's first
//! question does that.

#![cfg_attr(test, allow(dead_code))]

use super::protocol::REPORT_SIZE;
use std::ffi::{CStr, CString};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_DEVICE_NOT_CONNECTED, ERROR_GEN_FAILURE, ERROR_IO_PENDING, ERROR_OPERATION_ABORTED, GENERIC_READ, GENERIC_WRITE, GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadFile, WriteFile};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows_sys::Win32::UI::Input::{GetRawInputDeviceInfoW, GetRawInputDeviceList, RAWINPUTDEVICELIST, RID_DEVICE_INFO, RIDI_DEVICEINFO, RIDI_DEVICENAME, RIM_TYPEHID};

/// How long a report may take to be sent, in milliseconds (as long as Dolphin gives it).
const SENT_WITHIN_MS: u32 = 1000;
/// The longest path of a device that is believed, in characters.
const LONGEST_PATH: u32 = 4096;

/// Every HID device in the system's list of input devices: its maker's and its product's
/// numbers and the path it is opened by. No device is opened to ask. `None` when the system
/// would not say.
pub fn hid_devices() -> Option<Vec<(u16, u16, CString)>> {
    let size = size_of::<RAWINPUTDEVICELIST>() as u32;
    let mut count = 0u32;
    if unsafe { GetRawInputDeviceList(std::ptr::null_mut(), &mut count, size) } != 0 {
        return None;
    }
    // (A few more than there were: one may be plugged in between the two calls.)
    let mut list = vec![RAWINPUTDEVICELIST { hDevice: std::ptr::null_mut(), dwType: 0 }; count as usize + 8];
    let mut room = list.len() as u32;
    let got = unsafe { GetRawInputDeviceList(list.as_mut_ptr(), &mut room, size) };
    if got == u32::MAX {
        return None;
    }
    let mut found = Vec::new();
    for device in list.iter().take(got as usize).filter(|device| device.dwType == RIM_TYPEHID) {
        let mut info: RID_DEVICE_INFO = unsafe { std::mem::zeroed() };
        info.cbSize = size_of::<RID_DEVICE_INFO>() as u32;
        let mut size = info.cbSize;
        let read = unsafe { GetRawInputDeviceInfoW(device.hDevice, RIDI_DEVICEINFO, (&raw mut info).cast(), &mut size) };
        if read == 0 || read == u32::MAX {
            continue;
        }
        // (A HID device, by its kind above.)
        let hid = unsafe { info.Anonymous.hid };
        // Its name is its path: asked for with no room first, which says how long it is.
        let mut length = 0u32;
        unsafe { GetRawInputDeviceInfoW(device.hDevice, RIDI_DEVICENAME, std::ptr::null_mut(), &mut length) };
        if length == 0 || length > LONGEST_PATH {
            continue;
        }
        let mut name = vec![0u16; length as usize + 1];
        let mut room = name.len() as u32;
        let copied = unsafe { GetRawInputDeviceInfoW(device.hDevice, RIDI_DEVICENAME, name.as_mut_ptr().cast(), &mut room) };
        if copied == 0 || copied == u32::MAX {
            continue;
        }
        let end = name.iter().position(|unit| *unit == 0).unwrap_or(name.len());
        if let Ok(path) = CString::new(String::from_utf16_lossy(&name[..end])) {
            found.push((hid.dwVendorId as u16, hid.dwProductId as u16, path));
        }
    }
    Some(found)
}

/// True when the system's error number for a failed send means the remote is not there (and
/// not that the send was made the wrong way). Dolphin's notes have two: 995 is what Windows 11
/// says, at the first send, of a remote that has gone though it is still listed, and 31 what
/// a Mayflash DolphinBar (an adapter that shows four remotes) says of a place with none. 1167,
/// "not connected", is added here. (31 is a general number: should a system say it of a
/// remote that is there and was sent to the wrong way, the thread's one try of the other way
/// after every few of these still finds the remote.)
pub fn not_there(code: u32) -> bool {
    matches!(code, ERROR_OPERATION_ABORTED | ERROR_GEN_FAILURE | ERROR_DEVICE_NOT_CONNECTED)
}

/// What a read is given to write into, and how the system says that it is done: kept in one
/// place in memory for as long as a read may be under way.
struct Reading {
    overlapped: OVERLAPPED,
    /// As long as one report of the device, and no longer: the system fills what room there is
    /// with as many reports as have come.
    report: Vec<u8>,
    under_way: bool,
}

/// A remote, open for reading and sending.
pub struct Device {
    handle: HANDLE,
    /// Set by the system when a report has been sent, and when one has come.
    sent: HANDLE,
    came: HANDLE,
    reading: Box<Reading>,
}

impl Device {
    /// Opens the remote at `path`, shared with whoever else has it open (as Dolphin opens it);
    /// the system's error number when it will not open.
    pub fn open(path: &CStr) -> Result<Device, u32> {
        Device::open_reading(path, REPORT_SIZE)
    }

    /// Opens a device whose reports are `report` bytes long with their number.
    fn open_reading(path: &CStr, report: usize) -> Result<Device, u32> {
        let wide: Vec<u16> = path.to_string_lossy().encode_utf16().chain(Some(0)).collect();
        let handle = unsafe { CreateFileW(wide.as_ptr(), GENERIC_READ | GENERIC_WRITE, FILE_SHARE_READ | FILE_SHARE_WRITE, std::ptr::null(), OPEN_EXISTING, FILE_FLAG_OVERLAPPED, std::ptr::null_mut()) };
        if handle == INVALID_HANDLE_VALUE {
            return Err(unsafe { GetLastError() });
        }
        // (Reset by hand: the system resets each as a send or a read begins.)
        let events = [(); 2].map(|_| unsafe { CreateEventW(std::ptr::null(), 1, 0, std::ptr::null()) });
        if events.iter().any(|event| event.is_null()) {
            let code = unsafe { GetLastError() };
            for event in events.into_iter().filter(|event| !event.is_null()).chain(Some(handle)) {
                unsafe { CloseHandle(event) };
            }
            return Err(code);
        }
        let reading = Box::new(Reading { overlapped: unsafe { std::mem::zeroed() }, report: vec![0; report], under_way: false });
        Ok(Device { handle, sent: events[0], came: events[1], reading })
    }

    /// Sends one report, its number first, at exactly its own length; the system's error
    /// number when it could not be sent (also when it was not sent in time).
    pub fn write(&self, report: &[u8]) -> Result<(), u32> {
        let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
        overlapped.hEvent = self.sent;
        let mut written = 0u32;
        // (A send still under way when this returns would be written to `overlapped` after it
        // is gone: every way out below is with the send over.)
        if unsafe { WriteFile(self.handle, report.as_ptr(), report.len() as u32, &mut written, &mut overlapped) } != 0 {
            return Ok(());
        }
        let code = unsafe { GetLastError() };
        if code != ERROR_IO_PENDING {
            return Err(code);
        }
        if unsafe { WaitForSingleObject(self.sent, SENT_WITHIN_MS) } != WAIT_OBJECT_0 {
            // Not sent in time: it is taken back, and waited for until it is back.
            unsafe { CancelIoEx(self.handle, &overlapped) };
            unsafe { GetOverlappedResult(self.handle, &overlapped, &mut written, 1) };
            return Err(WAIT_TIMEOUT);
        }
        if unsafe { GetOverlappedResult(self.handle, &overlapped, &mut written, 0) } == 0 {
            return Err(unsafe { GetLastError() });
        }
        Ok(())
    }

    /// Waits up to `wait` milliseconds for a report from the remote, which comes with its
    /// number first: its length, 0 when none came, or the system's error number when the
    /// remote cannot be read. (A read that has not ended goes on: the next call waits for it.)
    pub fn read(&mut self, report: &mut [u8], wait: u32) -> Result<usize, u32> {
        let reading = &mut *self.reading;
        if !reading.under_way {
            reading.overlapped = unsafe { std::mem::zeroed() };
            reading.overlapped.hEvent = self.came;
            let done = unsafe { ReadFile(self.handle, reading.report.as_mut_ptr(), reading.report.len() as u32, std::ptr::null_mut(), &mut reading.overlapped) };
            if done == 0 {
                let code = unsafe { GetLastError() };
                if code != ERROR_IO_PENDING {
                    return Err(code);
                }
            }
            reading.under_way = true;
        }
        if unsafe { WaitForSingleObject(self.came, wait) } != WAIT_OBJECT_0 {
            return Ok(0);
        }
        let mut length = 0u32;
        let done = unsafe { GetOverlappedResult(self.handle, &reading.overlapped, &mut length, 0) };
        reading.under_way = false;
        if done == 0 {
            return Err(unsafe { GetLastError() });
        }
        let length = (length as usize).min(reading.report.len()).min(report.len());
        report[..length].copy_from_slice(&reading.report[..length]);
        Ok(length)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            if self.reading.under_way {
                // The read under way is taken back and waited for: the system writes to
                // `reading` until it is over.
                CancelIoEx(self.handle, &self.reading.overlapped);
                let mut length = 0u32;
                GetOverlappedResult(self.handle, &self.reading.overlapped, &mut length, 1);
            }
            CloseHandle(self.handle);
            CloseHandle(self.sent);
            CloseHandle(self.came);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_failed_send_says_of_the_remote() {
        // Gone though listed (995), an empty place on an adapter (31), not connected (1167).
        assert!(not_there(995) && not_there(31) && not_there(1167));
        // Sent the wrong way (87, 1784), not sent in time (258), refused (5): the remote may
        // be there.
        assert!(!not_there(87) && !not_there(1784) && !not_there(258) && !not_there(5));
    }

    /// The calls that send and read, tried on a file in place of a remote (a file opens, takes
    /// what is sent and gives it back by the same calls): a report is sent at exactly its own
    /// length, and what is there to read comes back with its length.
    #[test]
    fn a_report_is_sent_at_its_own_length_and_read_back() {
        let file = std::env::temp_dir().join(format!("sb4-wii-remote-own-{}.bin", std::process::id()));
        std::fs::write(&file, []).unwrap();
        let path = CString::new(file.to_str().unwrap()).unwrap();
        {
            let mut device = Device::open(&path).unwrap();
            // Nothing there yet: a read says so by the system's number (the end of the file),
            // and the next read starts afresh.
            let mut report = [0u8; 64];
            assert!(device.read(&mut report, 50).is_err() && !device.reading.under_way);
            device.write(&[0x16, 0x04, 0xA4, 0x00, 0xF0, 0x01, 0x55]).unwrap();
            device.write(&[0x12, 0x04, 0x37]).unwrap();
            // What was sent last lies over the start of what was sent before, at its own length.
            assert_eq!(device.read(&mut report, 50), Ok(7));
            assert_eq!(report[..7], [0x12, 0x04, 0x37, 0x00, 0xF0, 0x01, 0x55]);
            // Room for less than came: as much as there is room for.
            let mut short = [0u8; 2];
            assert_eq!((device.read(&mut short, 50), short), (Ok(2), [0x12, 0x04]));
        }
        assert_eq!(std::fs::read(&file).unwrap(), [0x12, 0x04, 0x37, 0x00, 0xF0, 0x01, 0x55]);
        std::fs::remove_file(&file).unwrap();
    }

    /// Lists the system's HID devices (each has a path and its numbers), then opens each that
    /// lets itself be opened, waits a moment for a report from it twice and lets go of it,
    /// with a read still under way where none came. (They are read with room for their longest
    /// reports, which a remote's 22 bytes are too short for; one that says nothing meanwhile
    /// shows the wait and the letting go.) Nothing is sent to any device. Run by hand: `cargo
    /// test -p sb4-input own -- --ignored --nocapture`; what it finds is printed.
    #[test]
    #[ignore = "opens this computer's HID devices to read each for a moment"]
    fn the_systems_devices_are_listed_and_read() {
        let all = hid_devices().expect("the system lists its input devices");
        println!("{} HID device(s)", all.len());
        for (vendor, product, path) in &all {
            let path = path.to_string_lossy();
            println!("  {vendor:04x}:{product:04x}, a path of {} characters starting {:?}", path.len(), path.chars().take(12).collect::<String>());
        }
        assert!(all.iter().all(|(_, _, path)| path.to_bytes().starts_with(b"\\\\?\\")));
        let mut waited = 0;
        for (vendor, product, path) in &all {
            match Device::open_reading(path, 4096) {
                Ok(mut device) => {
                    let mut report = [0u8; 4096];
                    let started = std::time::Instant::now();
                    let first = device.read(&mut report, 20);
                    let second = device.read(&mut report, 20);
                    waited += (first == Ok(0) && second == Ok(0) && device.reading.under_way) as usize;
                    println!("opened {vendor:04x}:{product:04x}: read {first:?}, then {second:?}, in {} ms", started.elapsed().as_millis());
                }
                Err(code) => println!("{vendor:04x}:{product:04x} does not open for reading and sending: Windows error {code}"),
            }
        }
        println!("{waited} of them said nothing, and were let go of with a read under way");
        // Opening what is not there says why.
        assert!(Device::open(c"\\\\?\\HID#VID_0000&PID_0000#no&such&device#{4d1e55b2-f16f-11cf-88cb-001111000030}").is_err());
    }
}
