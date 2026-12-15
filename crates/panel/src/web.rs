//! Optional loopback editor. Only the panel thread reads or edits musical state.
#[path = "web_macro.rs"]
mod macros;
#[path = "web_modulation.rs"]
mod modulation;
#[path = "web_projects.rs"]
mod projects;
#[path = "web_resources.rs"]
mod resources;
#[path = "web_samples.rs"]
mod samples;
#[path = "web_scene.rs"]
mod scenes;
#[path = "web_sequence.rs"]
mod sequence;
use crate::controls::Controls;
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderValue, Request, StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use music::Parameter;
use sequence::{RangeEdit, Step, StepEdit};
use serde::{Deserialize, Serialize};
use std::{
    io,
    net::{SocketAddr, TcpListener},
    sync::Arc,
    time::Duration,
};
use tokio::sync::{mpsc, oneshot};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    parameter: Parameter,
    value: i16,
}

#[derive(Serialize)]
struct View {
    clock_route: music::note_routing::ClockRoute,
    gpio_outputs: music::gpio::Outputs,
    cv_routes: Option<music::cv_routing::Routes>,
    note_routes: Option<music::note_routing::Routes>,
    input_mappings: Vec<music::control_input::InputMapping>,
    midi_mappings: Vec<music::midi::Mapping>,
    osc_mappings: Vec<music::osc::Mapping>,
    gpio_mappings: Vec<music::control_input::GpioMapping>,
    gpio_transport: music::gpio::TransportInputs,
    gpio_scenes: music::gpio::SceneInputs,
    receivers: Vec<crate::input::ReceiverStatus>,
    queues: [QueueUsage; 5],
    audio: Option<crate::audio::StreamReport>,
    transport_position: Option<(u64, u8)>,
    chain: Vec<music::scene_chain::ChainStep>,
    chain_run: u64,
    chain_step: Option<usize>,
    scenes: [scenes::Slot; 4],
    scene_timing: music::scene::RecallTime,
    scene_bars: u8,
    scene_status: String,
    scene_progress: Option<u8>,
    macros: [Option<music::macros::PerformanceMacro>; 2],
    route_offsets: Vec<[Option<i16>; 2]>,
    routes: Vec<[music::modulation::Route; 2]>,
    playing_step: Option<u8>,
    written: bool,
    steps: Vec<Step>,
    project: String,
    channels: Vec<String>,
    values: Vec<i16>,
}

#[derive(Serialize)]
struct QueueUsage {
    name: &'static str,
    waiting: usize,
    capacity: usize,
}
impl QueueUsage {
    fn read<T>(name: &'static str, queue: &concurrent_queue::ConcurrentQueue<T>) -> Self {
        Self {
            name,
            waiting: queue.len(),
            capacity: queue.capacity().expect("bounded engine queue"),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MappingEdit<T> {
    project: String,
    previous: Vec<T>,
    mappings: Vec<T>,
}

impl<T: PartialEq> MappingEdit<T> {
    fn validate(
        &self,
        project: &str,
        current: &[T],
        valid: impl Fn(&T) -> bool,
    ) -> Result<(), StatusCode> {
        if self.project != project || self.previous != current {
            return Err(StatusCode::CONFLICT);
        }
        if self.mappings.len() > music::control_input::MAX_MAPPINGS
            || !self.mappings.iter().all(valid)
        {
            return Err(StatusCode::UNPROCESSABLE_ENTITY);
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutputMappingEdit<T> {
    project: String,
    previous: Option<T>,
    inherit: bool,
    routes: T,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RouteEdit<T> {
    project: String,
    previous: T,
    route: T,
}
enum Command {
    Clock(RouteEdit<music::note_routing::ClockRoute>),
    GpioOutputs(RouteEdit<music::gpio::Outputs>),
    GpioTransport(RouteEdit<music::gpio::TransportInputs>),
    GpioScenes(RouteEdit<music::gpio::SceneInputs>),
    NoteMappings(OutputMappingEdit<music::note_routing::Routes>),
    CvMappings(Box<OutputMappingEdit<music::cv_routing::Routes>>),
    Mappings(MappingEdit<music::control_input::InputMapping>),
    OscMappings(MappingEdit<music::osc::Mapping>),
    GpioMappings(MappingEdit<music::control_input::GpioMapping>),
    MidiMappings(MappingEdit<music::midi::Mapping>),
    Read,
    Scene(scenes::Edit),
    Chain(scenes::ChainEdit),
    Parameter(Edit),
    Step(StepEdit),
    Mode(bool),
    Route(modulation::Edit),
    Macro(macros::Edit),
    Range(RangeEdit),
}

struct Query {
    channel: usize,
    command: Command,
    result: oneshot::Sender<Result<View, StatusCode>>,
}

pub struct Editor(mpsc::Receiver<Query>, scenes::Cache);

impl crate::ui::clients::QueuedClient for Editor {
    fn poll(
        &mut self,
        controls: &mut Controls,
        params: &crate::audio::Parameters,
        audio: Option<&crate::audio::Stats>,
        receivers: &[crate::input::ReceiverStatus],
    ) -> bool {
        let mut changed = false;
        for _ in 0..8 {
            let Ok(q) = self.0.try_recv() else { break };
            if q.result.is_closed() {
                continue;
            }
            let n = controls.sound.active_channels();
            if q.channel >= n {
                let _ = q.result.send(Err(StatusCode::NOT_FOUND));
                continue;
            }
            match q.command {
                Command::Read => {}
                Command::Parameter(edit) => {
                    let d = edit.parameter.descriptor();
                    if !(d.min..=d.max).contains(&edit.value) {
                        let _ = q.result.send(Err(StatusCode::UNPROCESSABLE_ENTITY));
                        continue;
                    }
                    controls.set_parameter(edit.parameter, q.channel, edit.value);
                    changed = true;
                }
                Command::Step(edit) => {
                    if let Err(error) =
                        controls.edit_written_step(q.channel, |s| edit.apply(s, q.channel))
                    {
                        let _ = q.result.send(Err(error));
                        continue;
                    }
                    changed = true;
                }
                Command::Range(edit) => {
                    if let Err(error) =
                        controls.edit_written_step(q.channel, |s| edit.apply(s, q.channel))
                    {
                        let _ = q.result.send(Err(error));
                        continue;
                    }
                    changed = true;
                }
                Command::GpioTransport(edit) => {
                    if edit.project != controls.project_name
                        || edit.previous != controls.gpio_transport
                    {
                        let _ = q.result.send(Err(StatusCode::CONFLICT));
                        continue;
                    }
                    controls.gpio_transport = edit.route;
                    changed = true;
                }
                Command::GpioScenes(edit) => {
                    if edit.project != controls.project_name
                        || edit.previous != controls.gpio_scenes
                    {
                        let _ = q.result.send(Err(StatusCode::CONFLICT));
                        continue;
                    }
                    if !edit.route.valid() {
                        let _ = q.result.send(Err(StatusCode::UNPROCESSABLE_ENTITY));
                        continue;
                    }
                    controls.gpio_scenes = edit.route;
                    changed = true;
                }
                Command::GpioOutputs(edit) => {
                    if edit.project != controls.project_name
                        || edit.previous != controls.sound.gpio_outputs
                    {
                        let _ = q.result.send(Err(StatusCode::CONFLICT));
                        continue;
                    }
                    if !edit.route.valid() {
                        let _ = q.result.send(Err(StatusCode::UNPROCESSABLE_ENTITY));
                        continue;
                    }
                    controls.sound.gpio_outputs = edit.route;
                    changed = true;
                }
                Command::Clock(edit) => {
                    if edit.project != controls.project_name
                        || edit.previous != controls.sound.clock_route
                    {
                        let _ = q.result.send(Err(StatusCode::CONFLICT));
                        continue;
                    }
                    if !edit.route.valid() {
                        let _ = q.result.send(Err(StatusCode::UNPROCESSABLE_ENTITY));
                        continue;
                    }
                    controls.sound.clock_route = edit.route;
                    changed = true;
                }
                Command::NoteMappings(edit) => {
                    if edit.project != controls.project_name
                        || edit.previous != controls.sound.note_routes
                    {
                        let _ = q.result.send(Err(StatusCode::CONFLICT));
                        continue;
                    }
                    controls.sound.note_routes = (!edit.inherit).then_some(edit.routes);
                    changed = true;
                }
                Command::CvMappings(edit) => {
                    if edit.project != controls.project_name
                        || edit.previous != controls.sound.cv_routes
                    {
                        let _ = q.result.send(Err(StatusCode::CONFLICT));
                        continue;
                    }
                    controls.sound.cv_routes = (!edit.inherit).then_some(edit.routes);
                    changed = true;
                }
                Command::Mappings(edit) => {
                    if let Err(error) = edit.validate(
                        &controls.project_name,
                        &controls.input_mappings,
                        music::control_input::InputMapping::valid,
                    ) {
                        let _ = q.result.send(Err(error));
                        continue;
                    }
                    controls.replace_input_mappings(edit.mappings);
                    changed = true;
                }
                Command::GpioMappings(edit) => {
                    if let Err(error) = edit.validate(
                        &controls.project_name,
                        &controls.gpio_mappings,
                        music::control_input::GpioMapping::valid,
                    ) {
                        let _ = q.result.send(Err(error));
                        continue;
                    }
                    controls.gpio_mappings = edit.mappings;
                    changed = true;
                }

                Command::OscMappings(edit) => {
                    if let Err(error) = edit.validate(
                        &controls.project_name,
                        &controls.osc_mappings,
                        music::osc::Mapping::valid,
                    ) {
                        let _ = q.result.send(Err(error));
                        continue;
                    }
                    controls.replace_osc_mappings(edit.mappings);
                    changed = true;
                }
                Command::MidiMappings(edit) => {
                    if let Err(error) = edit.validate(
                        &controls.project_name,
                        &controls.midi_mappings,
                        music::midi::Mapping::valid,
                    ) {
                        let _ = q.result.send(Err(error));
                        continue;
                    }
                    controls.replace_midi_mappings(edit.mappings);
                    changed = true;
                }
                Command::Chain(edit) => {
                    if let Err(error) = edit.apply(controls, audio.is_some()) {
                        let _ = q.result.send(Err(error));
                        continue;
                    }
                    changed = true;
                }
                Command::Scene(edit) => {
                    if let Err(error) = edit.apply(controls, q.channel, &mut self.1) {
                        let _ = q.result.send(Err(error));
                        continue;
                    }
                    changed = true;
                }
                Command::Macro(edit) => {
                    if let Err(error) = edit.apply(controls) {
                        let _ = q.result.send(Err(error));
                        continue;
                    }
                    changed = true;
                }
                Command::Route(edit) => {
                    if let Err(error) = edit.apply(&mut controls.sound, q.channel) {
                        let _ = q.result.send(Err(error));
                        continue;
                    }
                    changed = true;
                }
                Command::Mode(written) => {
                    controls.select_part_mode(q.channel, written);
                    changed = true;
                }
            }
            let playing =
                params.display_steps[q.channel].load(std::sync::atomic::Ordering::Relaxed);
            let _ = q.result.send(Ok(View {
                receivers: receivers.to_vec(),
                queues: [
                    QueueUsage {
                        name: "Browser requests",
                        waiting: self.0.len(),
                        capacity: self.0.max_capacity(),
                    },
                    QueueUsage::read("Completed instrument cycles", &params.completed_cycles),
                    QueueUsage::read("Scene-chain requests", &params.chain_request),
                    QueueUsage::read("Scene-chain updates", &params.chain_progress),
                    QueueUsage::read("Scene-fade updates", &params.fade_progress),
                ],
                audio: audio.map(|stats| stats.report()),
                transport_position: audio.and_then(|_| {
                    let position = params.bar_beat.load(std::sync::atomic::Ordering::Relaxed);
                    (position != 0).then_some((position >> 8, (position & 255) as u8))
                }),
                input_mappings: controls.input_mappings.clone(),
                midi_mappings: controls.midi_mappings.clone(),
                osc_mappings: controls.osc_mappings.clone(),
                gpio_mappings: controls.gpio_mappings.clone(),
                gpio_transport: controls.gpio_transport,
                gpio_scenes: controls.gpio_scenes,
                cv_routes: controls.sound.cv_routes,
                note_routes: controls.sound.note_routes,
                clock_route: controls.sound.clock_route,
                gpio_outputs: controls.sound.gpio_outputs,
                chain: controls.scene_chain.clone(),
                chain_run: controls.chain_id(),
                chain_step: controls.playing_chain_step(),
                scenes: self.1.read(controls),
                scene_timing: controls.scene_timing,
                scene_bars: controls.scene_bars,
                scene_status: controls.live_scene(),
                scene_progress: controls.scene_progress(),
                macros: controls.macros.clone(),
                route_offsets: params.route_offsets[..n]
                    .iter()
                    .map(|slots| {
                        std::array::from_fn(|i| {
                            let value = slots[i].load(std::sync::atomic::Ordering::Relaxed);
                            (value != i16::MIN).then_some(value)
                        })
                    })
                    .collect(),
                routes: controls.sound.routes[..n].to_vec(),
                playing_step: playing.checked_add(1),
                written: controls.sound.active_pattern(q.channel).is_some(),
                steps: (0..usize::from(controls.sound.lengths[q.channel]))
                    .map(|i| Step::read(&controls.sound, q.channel, i))
                    .collect(),
                project: controls.project_name.clone(),
                channels: controls.channel_names[..n].to_vec(),
                values: Parameter::ALL
                    .iter()
                    .map(|p| p.value(&controls.sound, q.channel))
                    .collect(),
            }));
        }
        changed
    }
}

#[derive(Clone)]
struct Server {
    sample_upload: Arc<tokio::sync::Semaphore>,
    sender: mpsc::Sender<Query>,
    catalog: Arc<str>,
    resources: Arc<std::sync::Mutex<resources::Sampler>>,
}

async fn query(server: Server, channel: usize, command: Command) -> Result<Json<View>, StatusCode> {
    let channel = channel.checked_sub(1).ok_or(StatusCode::NOT_FOUND)?;
    let (result, reply) = oneshot::channel();
    server
        .sender
        .try_send(Query {
            channel,
            command,
            result,
        })
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    tokio::time::timeout(Duration::from_secs(2), reply)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?
        .map(Json)
}

async fn current(
    State(server): State<Server>,
    Path(channel): Path<usize>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::Read).await
}

async fn edit(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<Edit>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::Parameter(edit)).await
}

async fn edit_step(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<StepEdit>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::Step(edit)).await
}

async fn edit_gpio_scenes(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<RouteEdit<music::gpio::SceneInputs>>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::GpioScenes(edit)).await
}
async fn edit_gpio_transport(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<RouteEdit<music::gpio::TransportInputs>>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::GpioTransport(edit)).await
}
async fn edit_gpio_outputs(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<RouteEdit<music::gpio::Outputs>>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::GpioOutputs(edit)).await
}
async fn edit_clock(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<RouteEdit<music::note_routing::ClockRoute>>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::Clock(edit)).await
}
async fn edit_note_mappings(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<OutputMappingEdit<music::note_routing::Routes>>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::NoteMappings(edit)).await
}
async fn edit_cv_mappings(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<OutputMappingEdit<music::cv_routing::Routes>>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::CvMappings(Box::new(edit))).await
}
async fn edit_mappings(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<MappingEdit<music::control_input::InputMapping>>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::Mappings(edit)).await
}

async fn edit_gpio_mappings(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<MappingEdit<music::control_input::GpioMapping>>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::GpioMappings(edit)).await
}
async fn edit_osc_mappings(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<MappingEdit<music::osc::Mapping>>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::OscMappings(edit)).await
}

async fn edit_midi_mappings(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<MappingEdit<music::midi::Mapping>>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::MidiMappings(edit)).await
}

async fn edit_chain(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<scenes::ChainEdit>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::Chain(edit)).await
}

async fn edit_scene(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<scenes::Edit>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::Scene(edit)).await
}

async fn edit_macro(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<macros::Edit>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::Macro(edit)).await
}

async fn edit_route(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<modulation::Edit>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::Route(edit)).await
}

async fn edit_range(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(edit): Json<RangeEdit>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::Range(edit)).await
}

async fn set_written(
    State(server): State<Server>,
    Path(channel): Path<usize>,
    Json(written): Json<bool>,
) -> Result<Json<View>, StatusCode> {
    query(server, channel, Command::Mode(written)).await
}

async fn local_only(State(authority): State<String>, req: Request<Body>, next: Next) -> Response {
    let headers = req.headers();
    if headers.get(header::HOST).and_then(|h| h.to_str().ok()) != Some(authority.as_str())
        || headers.get(header::ORIGIN).is_some_and(|h| {
            h.to_str().ok().and_then(|s| s.strip_prefix("http://")) != Some(authority.as_str())
        })
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = next.run(req).await;
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
        .headers_mut()
        .insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    response
}

pub(crate) const CLIENT: crate::ui::clients::InterfaceClient =
    crate::ui::clients::InterfaceClient {
        label: "Web editor",
        attach: |_| Ok(configured()?.map(|editor| Box::new(editor) as crate::ui::clients::Poll)),
    };

fn configured() -> crate::Result<Option<Editor>> {
    let setting = match std::env::var("PULSE_GARDEN_WEB_LISTEN") {
        Ok(s) => s,
        Err(std::env::VarError::NotPresent) => {
            match std::fs::read_to_string(crate::storage::data_dir()?.join("web-listen.txt")) {
                Ok(s) => s,
                Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(e.into()),
            }
        }
        Err(e) => return Err(e.into()),
    };
    let addr: SocketAddr = setting.trim().parse()?;
    if !addr.ip().is_loopback() {
        return Err("web editor requires a loopback address".into());
    }
    let listener = TcpListener::bind(addr)?;
    listener.set_nonblocking(true)?;
    let addr = listener.local_addr()?;
    let (sender, requests) = mpsc::channel(32);
    let server = Server {
        sample_upload: Arc::new(tokio::sync::Semaphore::new(1)),
        sender: sender.clone(),
        resources: Default::default(),
        catalog: serde_json::to_string(&music::parameters::catalog())?.into(),
    };
    let app = Router::new()
        .route("/", get(|| async { Html(include_str!("web.html")) }))
        .route(
            "/api/parameters",
            get(|State(s): State<Server>| async move {
                (
                    [(header::CONTENT_TYPE, "application/json")],
                    s.catalog.to_string(),
                )
            }),
        )
        .route(
            "/api/resources",
            get(|State(s): State<Server>| async move {
                tokio::task::spawn_blocking(move || {
                    s.resources
                        .lock()
                        .map(|mut sampler| Json(sampler.read()))
                        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
                })
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
            }),
        )
        .route(
            "/api/projects/{slot}",
            get(projects::download).post(projects::upload),
        )
        .route("/api/samples", get(samples::slots))
        .route("/api/samples/{slot}", get(samples::wav))
        .route(
            "/api/samples/{slot}/import/{normalize}",
            post(samples::upload),
        )
        .route(
            "/samples.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript")],
                    include_str!("web_samples.js"),
                )
            }),
        )
        .route("/api/channel/{channel}", get(current))
        .route("/api/channel/{channel}/parameter", post(edit))
        .route("/api/channel/{channel}/step", post(edit_step))
        .route(
            "/api/phrase-tools",
            get(|| async {
                Json(
                    music::transform::PhraseAdjustment::REGISTRY
                        .iter()
                        .map(|entry| (entry.tool, entry.label))
                        .collect::<Vec<_>>(),
                )
            }),
        )
        .route("/api/channel/{channel}/range", post(edit_range))
        .route("/api/channel/{channel}/written", post(set_written))
        .route("/api/route-options", get(modulation::options))
        .route("/api/channel/{channel}/route", post(edit_route))
        .route(
            "/modulation.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript")],
                    include_str!("web_modulation.js"),
                )
            }),
        )
        .route(
            "/scenes.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript")],
                    include_str!("web_scene.js"),
                )
            }),
        )
        .route(
            "/chain.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript")],
                    include_str!("web_chain.js"),
                )
            }),
        )
        .route(
            "/api/channel/{channel}/chain",
            post(edit_chain).layer(DefaultBodyLimit::max(16384)),
        )
        .route(
            "/api/channel/{channel}/input-mappings",
            post(edit_mappings).layer(DefaultBodyLimit::max(32768)),
        )
        .route(
            "/api/channel/{channel}/gpio-mappings",
            post(edit_gpio_mappings).layer(DefaultBodyLimit::max(32768)),
        )
        .route(
            "/api/channel/{channel}/osc-mappings",
            post(edit_osc_mappings).layer(DefaultBodyLimit::max(32768)),
        )
        .route(
            "/api/channel/{channel}/midi-mappings",
            post(edit_midi_mappings).layer(DefaultBodyLimit::max(32768)),
        )
        .route(
            "/mappings.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript")],
                    include_str!("web_mappings.js"),
                )
            }),
        )
        .route(
            "/api/channel/{channel}/note-mappings",
            post(edit_note_mappings),
        )
        .route(
            "/note-mappings.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript")],
                    include_str!("web_note_mappings.js"),
                )
            }),
        )
        .route("/api/channel/{channel}/cv-mappings", post(edit_cv_mappings))
        .route("/api/channel/{channel}/gpio-scenes", post(edit_gpio_scenes))
        .route(
            "/api/channel/{channel}/gpio-transport",
            post(edit_gpio_transport),
        )
        .route(
            "/api/channel/{channel}/gpio-outputs",
            post(edit_gpio_outputs),
        )
        .route("/api/channel/{channel}/clock-route", post(edit_clock))
        .route(
            "/api/clock-resolutions",
            get(|| async { Json(music::note_routing::ClockRoute::RESOLUTIONS) }),
        )
        .route(
            "/clock-routing.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript")],
                    include_str!("web_clock_routing.js"),
                )
            }),
        )
        .route("/api/scene-options", get(scenes::options))
        .route("/api/channel/{channel}/scene", post(edit_scene))
        .route("/api/macro-options", get(macros::options))
        .route(
            "/api/channel/{channel}/macro",
            post(edit_macro).layer(DefaultBodyLimit::max(32768)),
        )
        .route(
            "/macros.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript")],
                    include_str!("web_macro.js"),
                )
            }),
        )
        .layer(DefaultBodyLimit::max(4096))
        .layer(middleware::from_fn_with_state(addr.to_string(), local_only))
        .with_state(server);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    std::thread::Builder::new()
        .name("panel-web".into())
        .spawn(move || {
            if let Err(error) = runtime.block_on(async move {
                axum::serve(tokio::net::TcpListener::from_std(listener)?, app)
                    .with_graceful_shutdown(async move { sender.closed().await })
                    .await
            }) {
                eprintln!("Web editor: {error}");
            }
        })?;
    eprintln!("Web editor listening on http://{addr}/");
    Ok(Some(Editor(requests, scenes::Cache::default())))
}
