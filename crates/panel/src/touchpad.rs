//! Read single-contact reports from the Flipper pad while its playing surface is focused.
use evdev::{AbsoluteAxisCode, Device, EventSummary, KeyCode, SynchronizationCode};
use slint::ComponentHandle;
use std::{
    fs, io,
    path::Path,
    time::{Duration, Instant},
};

const NAME: &str = "Flipper One Touchpad";

struct Axis {
    min: i32,
    max: i32,
    value: i32,
}
impl Axis {
    fn percent(&self) -> i32 {
        let span = i64::from(self.max) - i64::from(self.min);
        let pos = i64::from(self.value.clamp(self.min, self.max)) - i64::from(self.min);
        ((pos * 100 + span / 2) / span) as i32
    }
}

struct Pad {
    device: Device,
    x: Axis,
    y: Axis,
    down: bool,
    wait_for_lift: bool,
    last: Option<[i32; 2]>,
}

impl Pad {
    fn find() -> io::Result<Option<Self>> {
        for entry in fs::read_dir("/sys/class/input")? {
            let entry = entry?;
            let node = entry.file_name();
            if !node.as_encoded_bytes().starts_with(b"event") {
                continue;
            }
            if !fs::read_to_string(entry.path().join("device/name"))
                .is_ok_and(|name| name.trim() == NAME)
            {
                continue;
            }
            let device = Device::open(Path::new("/dev/input").join(node))?;
            if device.name() != Some(NAME) {
                continue;
            }
            device.set_nonblocking(true)?;
            let mut x = None;
            let mut y = None;
            for (code, info) in device.get_absinfo()? {
                if info.minimum() >= info.maximum() {
                    continue;
                }
                let axis = Axis {
                    min: info.minimum(),
                    max: info.maximum(),
                    value: info.value(),
                };
                match code {
                    AbsoluteAxisCode::ABS_X => x = Some(axis),
                    AbsoluteAxisCode::ABS_Y => y = Some(axis),
                    _ => {}
                }
            }
            let (Some(x), Some(y)) = (x, y) else {
                return Err(io::Error::other("touchpad has no calibrated X/Y axes"));
            };
            let down = device.get_key_state()?.contains(KeyCode::BTN_TOUCH);
            return Ok(Some(Self {
                device,
                x,
                y,
                down,
                wait_for_lift: down,
                last: None,
            }));
        }
        Ok(None)
    }

    fn poll(&mut self, mut update: impl FnMut(i32, i32)) -> io::Result<()> {
        let events = match self.device.fetch_events() {
            Ok(events) => events,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Ok(()),
            Err(e) => return Err(e),
        };
        for event in events {
            match event.destructure() {
                EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_X, value) => {
                    self.x.value = value
                }
                EventSummary::AbsoluteAxis(_, AbsoluteAxisCode::ABS_Y, value) => {
                    self.y.value = value
                }
                EventSummary::Key(_, KeyCode::BTN_TOUCH, value) => self.down = value != 0,
                EventSummary::Synchronization(_, SynchronizationCode::SYN_REPORT, _) => {
                    if !self.down {
                        self.wait_for_lift = false;
                        if self.last.take().is_some() {
                            update(-1, -1);
                        }
                    } else if !self.wait_for_lift {
                        let pos = [self.x.percent(), 100 - self.y.percent()];
                        if self.last != Some(pos) {
                            update(pos[0], pos[1]);
                            self.last = Some(pos);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

pub(super) fn connect(panel: &crate::ui::Panel) {
    let weak = panel.as_weak();
    let active_timer = std::cell::Cell::new(None);
    panel.on_physical_pad_changed(move |active| {
        drop(active_timer.take());
        if active {
            let timer = slint::Timer::default();
            let weak = weak.clone();
            let mut pad = None;
            let mut retry = Instant::now();
            let mut reported_error = false;
            timer.start(
                slint::TimerMode::Repeated,
                Duration::from_millis(8),
                move || {
                    if pad.is_none() && Instant::now() >= retry {
                        match Pad::find() {
                            Ok(found) => pad = found,
                            Err(e) if !reported_error => {
                                eprintln!("Flipper touchpad: {e}");
                                reported_error = true;
                            }
                            Err(_) => {}
                        }
                        retry = Instant::now() + Duration::from_secs(1);
                    }
                    if let Some(reader) = &mut pad
                        && let Some(panel) = weak.upgrade()
                        && reader
                            .poll(|x, y| {
                                if x < 0 {
                                    panel.invoke_lift_pad()
                                } else {
                                    panel.invoke_move_pad(x, y)
                                }
                            })
                            .is_err()
                    {
                        panel.invoke_lift_pad();
                        pad = None;
                    }
                },
            );
            active_timer.set(Some(timer));
        }
    });
}
