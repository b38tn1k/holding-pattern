//! Compiled interface clients attach to one panel-thread session.
use super::*;

pub(crate) struct Session {
    pub panel: slint::Weak<Panel>,
    pub controls: Rc<RefCell<Controls>>,
    pub parameters: Arc<Parameters>,
    pub stats: Option<Arc<audio::Stats>>,
    pub receivers: Rc<RefCell<Vec<crate::input::ReceiverStatus>>>,
    pub(super) checkpoint: Rc<RefCell<music::project::Project>>,
    pub(super) capture: Option<Arc<crate::recording::Capture>>,
    pub(super) take: Rc<RefCell<Option<crate::recording::Take>>>,
    pub(super) musical_take: Rc<RefCell<Option<crate::take_capture::Take>>>,
}

/// Poll on the panel thread. Return true when commands changed musical state.
pub(crate) trait QueuedClient {
    fn poll(
        &mut self,
        controls: &mut Controls,
        params: &Parameters,
        audio: Option<&audio::Stats>,
        receivers: &[crate::input::ReceiverStatus],
    ) -> bool;
}

pub(crate) type Poll = Box<dyn QueuedClient>;

pub(crate) struct InterfaceClient {
    pub label: &'static str,
    /// Bind native events directly, or return a poller for queued commands.
    pub attach: fn(&Session) -> Result<Option<Poll>>,
}

const CLIENTS: &[InterfaceClient] = &[super::PANEL_CLIENT, crate::web::CLIENT];

pub(super) fn start(session: Session) -> slint::Timer {
    let mut pollers = Vec::new();
    for client in CLIENTS {
        match (client.attach)(&session) {
            Ok(Some(poll)) => pollers.push(poll),
            Ok(None) => {}
            Err(error) => {
                eprintln!("{}: {error}", client.label);
                let mut controls = session.controls.borrow_mut();
                controls.status = format!("{} unavailable", client.label);
                if let Some(panel) = session.panel.upgrade() {
                    display(&panel, &controls);
                }
            }
        }
    }
    let timer = slint::Timer::default();
    if !pollers.is_empty() {
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(15),
            move || {
                let mut c = session.controls.borrow_mut();
                let redraw = poll_clients(
                    &mut pollers,
                    &mut c,
                    &session.parameters,
                    session.stats.as_deref(),
                    &session.receivers.borrow(),
                );
                if redraw && let Some(panel) = session.panel.upgrade() {
                    display(&panel, &c);
                }
            },
        );
    }
    timer
}

fn poll_clients(
    pollers: &mut [Poll],
    c: &mut Controls,
    params: &Parameters,
    stats: Option<&audio::Stats>,
    receivers: &[crate::input::ReceiverStatus],
) -> bool {
    params.observe_gesture_clock(c);
    let mut redraw = params.observe_phrases(c);
    if let Ok(update) = params.chain_progress.pop() {
        redraw |= c.receive_chain(update);
    }
    for poll in pollers {
        if poll.poll(c, params, stats, receivers) {
            publish_edit(c, params);
            redraw = true;
        }
    }
    redraw
}

pub(super) fn publish_edit(c: &mut Controls, params: &Parameters) {
    if let Some(request) = c.take_phrase_request() {
        params.stage_phrases(request);
    }
    if let Some(request) = c.take_chain_request()
        && let Err(e) = params.stage_chain(request)
    {
        c.stop_chain();
        c.status = e.to_string();
    }
    if let Some(error) = params.publish(c.audio_state(), c.queued_scene, c.scene_cursor()) {
        c.status = error;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempoClient {
        expected: u8,
        edit: Option<u8>,
    }

    impl QueuedClient for TempoClient {
        fn poll(
            &mut self,
            controls: &mut Controls,
            _: &Parameters,
            _: Option<&audio::Stats>,
            _: &[crate::input::ReceiverStatus],
        ) -> bool {
            assert_eq!(controls.sound.tempo, self.expected);
            if let Some(tempo) = self.edit {
                controls.sound.tempo = tempo;
                true
            } else {
                false
            }
        }
    }

    #[test]
    fn queued_clients_share_edits_and_only_writes_publish_audio_state() {
        let mut controls = Controls::default();
        let params = Parameters::new(controls.sound);
        let initial_revision = params.next_revision();
        let mut clients: [Poll; 2] = [
            Box::new(TempoClient {
                expected: controls.sound.tempo,
                edit: Some(143),
            }),
            Box::new(TempoClient {
                expected: 143,
                edit: None,
            }),
        ];
        assert!(poll_clients(
            &mut clients,
            &mut controls,
            &params,
            None,
            &[]
        ));
        assert_eq!(params.next_revision(), initial_revision + 2);
        assert!(!poll_clients(
            &mut clients[1..],
            &mut controls,
            &params,
            None,
            &[]
        ));
        assert_eq!(params.next_revision(), initial_revision + 2);
    }
}
