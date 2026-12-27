//! The list of changes, ready to be pasted: as a table with tabs into an e-mail, and into Excel so that every value stays the text that it is.

/// The table once more as a page of HTML, with the head that Windows wants: it says at which byte the page and the table begin and end.
pub fn as_html(table: &str, from_right_to_left: bool) -> String {
    const HEAD: usize = "Version:0.9\r\nStartHTML:0000000000\r\nEndHTML:0000000000\r\nStartFragment:0000000000\r\nEndFragment:0000000000\r\n".len();
    let direction = if from_right_to_left {
        " dir=\"rtl\""
    } else {
        ""
    };
    let before = "<html><body>\r\n<!--StartFragment-->";
    let behind = "<!--EndFragment-->\r\n</body></html>";
    let mut inner = format!("<table{direction}>");
    for line in table.lines() {
        inner += "<tr>";
        for value in line.split('\t') {
            inner += "<td style='mso-number-format:\"\\@\"'>"; // Excel's own word for: this is text, never a number or a day
            inner += &escaped(value);
            inner += "</td>";
        }
        inner += "</tr>\r\n";
    }
    inner += "</table>";
    let start = HEAD + before.len();
    let end = start + inner.len();
    let page_end = end + behind.len();
    format!(
        "Version:0.9\r\nStartHTML:{HEAD:010}\r\nEndHTML:{page_end:010}\r\nStartFragment:{start:010}\r\nEndFragment:{end:010}\r\n{before}{inner}{behind}"
    )
}

/// HTML makes one space out of many. This is how Office writes them down.
fn escaped(value: &str) -> String {
    let value = value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let mut out = String::with_capacity(value.len());
    let mut rest = value.as_str();
    while let Some(at) = rest.find("  ") {
        let run = rest[at..].len() - rest[at..].trim_start_matches(' ').len();
        out += &rest[..at];
        out += "<span style='mso-spacerun:yes'>";
        out += &rest[at..at + run];
        out += "</span>";
        rest = &rest[at + run..];
    }
    out + rest
}

#[cfg(windows)]
pub use of_windows::copy;
#[cfg(all(test, windows))]
pub use of_windows::pasted;

#[cfg(windows)]
mod of_windows {
    use std::ffi::c_void;
    use std::time::Duration;

    use windows::Win32::Foundation::HWND;
    use windows::core::{BOOL, PCWSTR, w};

    use super::as_html;

    // The crate has these in parts that we do not use for anything else
    windows::core::link!("user32.dll" "system" fn OpenClipboard(window: HWND) -> BOOL);
    windows::core::link!("user32.dll" "system" fn EmptyClipboard() -> BOOL);
    windows::core::link!("user32.dll" "system" fn CloseClipboard() -> BOOL);
    windows::core::link!("user32.dll" "system" fn SetClipboardData(format: u32, memory: *mut c_void) -> *mut c_void);
    windows::core::link!("user32.dll" "system" fn RegisterClipboardFormatW(name: PCWSTR) -> u32);
    windows::core::link!("kernel32.dll" "system" fn GlobalAlloc(how: u32, bytes: usize) -> *mut c_void);
    windows::core::link!("kernel32.dll" "system" fn GlobalFree(memory: *mut c_void) -> *mut c_void);
    windows::core::link!("kernel32.dll" "system" fn GlobalLock(memory: *mut c_void) -> *mut c_void);
    windows::core::link!("kernel32.dll" "system" fn GlobalUnlock(memory: *mut c_void) -> BOOL);

    const UNICODE_TEXT: u32 = 13;
    const MOVEABLE: u32 = 2;

    /// Lines with tabs between the values. False: another program holds the clipboard for longer than a moment, or Windows has not
    /// taken both forms. Then the old contents can still be there, and the person has to know it.
    pub fn copy(window: HWND, table: &str, from_right_to_left: bool) -> bool {
        let mut letters: Vec<u16> = table.encode_utf16().collect();
        letters.push(0);
        let letters: Vec<u8> = letters.into_iter().flat_map(u16::to_le_bytes).collect();
        let mut page = as_html(table, from_right_to_left).into_bytes();
        page.push(0);
        // SAFETY: the clipboard is closed again, and it is only changed while it belongs to us
        unsafe {
            if !opened(window) {
                return false;
            }
            let is_empty = EmptyClipboard().as_bool();
            let has_letters = give(UNICODE_TEXT, &letters);
            let has_page = give(RegisterClipboardFormatW(w!("HTML Format")), &page);
            let _ = CloseClipboard();
            is_empty && has_letters && has_page
        }
    }

    unsafe fn opened(window: HWND) -> bool {
        for _ in 0..20 {
            // SAFETY: takes a handle
            if unsafe { OpenClipboard(window) }.as_bool() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// False: Windows has not taken it.
    unsafe fn give(format: u32, bytes: &[u8]) -> bool {
        // SAFETY: as many bytes are written as were asked for. The memory belongs to Windows as soon as it has taken it, and to us when it says no
        unsafe {
            let memory = GlobalAlloc(MOVEABLE, bytes.len());
            let place = GlobalLock(memory);
            if !place.is_null() {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), place.cast(), bytes.len());
                let _ = GlobalUnlock(memory);
            }
            let is_taken = !place.is_null() && !SetClipboardData(format, memory).is_null();
            if !is_taken {
                GlobalFree(memory);
            }
            is_taken
        }
    }

    #[cfg(test)]
    windows::core::link!("user32.dll" "system" fn GetClipboardData(format: u32) -> *mut c_void);
    #[cfg(test)]
    windows::core::link!("kernel32.dll" "system" fn GlobalSize(memory: *mut c_void) -> usize);

    /// The text and the page of HTML that another program gets when somebody pastes there.
    #[cfg(test)]
    pub fn pasted() -> (String, String) {
        // SAFETY: the clipboard is open while its memory is read
        let (letters, page) = unsafe {
            assert!(opened(HWND::default()));
            let letters = taken(UNICODE_TEXT);
            let page = taken(RegisterClipboardFormatW(w!("HTML Format")));
            let _ = CloseClipboard();
            (letters, page)
        };
        let letters = letters.as_chunks::<2>().0.iter();
        let letters = letters.map(|two| u16::from_le_bytes(*two));
        let letters: Vec<u16> = letters.take_while(|letter| *letter != 0).collect();
        let page = page.into_iter().take_while(|byte| *byte != 0).collect();
        let text = String::from_utf16(&letters).unwrap();
        (text, String::from_utf8(page).unwrap())
    }

    /// The memory can be longer than what was written into it.
    #[cfg(test)]
    unsafe fn taken(format: u32) -> Vec<u8> {
        // SAFETY: Windows says how long the memory is, and nobody changes it before the clipboard is closed
        unsafe {
            let memory = GetClipboardData(format);
            let place = GlobalLock(memory);
            assert!(!place.is_null(), "format {format} is not there");
            let bytes = std::slice::from_raw_parts(place.cast::<u8>(), GlobalSize(memory));
            let bytes = bytes.to_vec();
            let _ = GlobalUnlock(memory);
            bytes
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(page: &str, name: &str) -> usize {
        let found = page
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(':'));
        found
            .and_then(|number| number.parse().ok())
            .expect("a number")
    }

    #[test]
    fn the_head_says_where_the_table_begins_and_ends() {
        let page = as_html("5\tقهوة\t14.00\r\n9\ta<b>&c\t24", false);
        assert!(page[number(&page, "StartHTML")..number(&page, "EndHTML")].starts_with("<html>"));
        assert_eq!(number(&page, "EndHTML"), page.len());
        let table = &page[number(&page, "StartFragment")..number(&page, "EndFragment")];
        assert!(
            table.starts_with("<table>") && table.ends_with("</table>"),
            "{table}"
        );
        assert_eq!(
            (table.matches("<tr>").count(), table.matches("<td ").count()),
            (2, 6)
        );
        assert!(table.contains(">a&lt;b&gt;&amp;c</td>"));
    }

    #[test]
    fn excel_takes_every_value_as_text() {
        let page = as_html("0501234567\t3-4", true);
        assert_eq!(page.matches(r#"mso-number-format:"\@""#).count(), 2);
        assert!(page.contains("<table dir=\"rtl\">"));
    }

    #[test]
    fn many_spaces_stay_many() {
        assert_eq!(escaped("a b"), "a b");
        assert_eq!(
            escaped("a   b  c"),
            "a<span style='mso-spacerun:yes'>   </span>b<span style='mso-spacerun:yes'>  </span>c"
        );
    }
}
