//! The small yellow window that says more while the mouse rests: the help of a box, and the whole of a value that is cut.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, PWSTR, Result};

use super::draw;
use super::layout::{Area, Scale};
use super::win32::{instance, send, send_to};

const WIDEST: i32 = 420;

/// The tip of one control. It goes with the control, or when this is dropped.
pub struct Tip {
    window: HWND,
    tool: HWND,
}

impl Tip {
    pub fn new(
        owner: HWND,
        tool: HWND,
        area: Area,
        text: &str,
        scale: Scale,
        from_right_to_left: bool,
    ) -> Result<Tip> {
        let turned = if from_right_to_left {
            WS_EX_LAYOUTRTL
        } else {
            WINDOW_EX_STYLE(0)
        };
        let style = WS_POPUP | WINDOW_STYLE(TTS_ALWAYSTIP | TTS_NOPREFIX);
        // SAFETY: a window of ours that belongs to `owner`
        let window = unsafe {
            CreateWindowExW(
                turned,
                TOOLTIPS_CLASSW,
                PCWSTR::null(),
                style,
                0,
                0,
                0,
                0,
                Some(owner),
                None,
                Some(instance()),
                None,
            )?
        };
        send(window, TTM_SETMAXTIPWIDTH, 0, scale.px(WIDEST) as isize);
        let tip = Tip { window, tool };
        tip.tell(TTM_ADDTOOLW, area, text);
        Ok(tip)
    }

    /// From now on for another place in the same control. Without a text nothing is shown there.
    pub fn moves_to(&self, area: Area, text: &str) {
        send(self.window, TTM_POP, 0, 0);
        self.tell(TTM_NEWTOOLRECTW, area, text);
        self.tell(TTM_UPDATETIPTEXTW, area, text);
    }

    fn tell(&self, message: u32, area: Area, text: &str) {
        let text = HSTRING::from(draw::with_our_digits(text).as_ref());
        let mut tool = TTTOOLINFOW {
            cbSize: size_of::<TTTOOLINFOW>() as u32,
            uFlags: TTF_SUBCLASS, // it watches the mouse itself
            hwnd: self.tool,
            uId: 1,
            rect: draw::rect(area),
            lpszText: PWSTR(text.as_ptr().cast_mut()), // only read, and copied
            ..Default::default()
        };
        send_to(self.window, message, 0, &mut tool);
    }
}

impl Drop for Tip {
    fn drop(&mut self) {
        // SAFETY: made in `new`. When the owner is gone already, so is this window, and Windows says no
        let _ = unsafe { DestroyWindow(self.window) };
    }
}
