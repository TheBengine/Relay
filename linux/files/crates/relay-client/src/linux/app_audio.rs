//! The sound of one app, from the desktop's sound server (PulseAudio, or
//! PipeWire in its place): each stream the app plays is listened to by itself.
//! Never the microphone, and never everything the PC plays.
use crate::{capture::CaptureSource, linux::screen};
use libpulse_binding::{
    context::{Context, FlagSet as ContextFlags, State as ContextState},
    def::BufferAttr,
    mainloop::standard::{IterateResult, Mainloop},
    sample::{Format, Spec},
    stream::{FlagSet, PeekResult, State, Stream},
};
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet, VecDeque},
    rc::Rc,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub struct ProcessAudioFrame {
    pub samples: Vec<i16>,
    pub timestamp_us: i64,
}

pub struct ProcessAudioSession {
    stop: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    errors: Arc<Mutex<Option<String>>>,
    owner: Option<JoinHandle<()>>,
}

impl ProcessAudioSession {
    #[cfg(test)]
    pub(crate) fn synthetic() -> Self {
        Self {
            stop: Arc::new(AtomicBool::new(false)),
            ready: Arc::new(AtomicBool::new(true)),
            errors: Arc::new(Mutex::new(None)),
            owner: None,
        }
    }
    pub fn start(source: &CaptureSource, sender: SyncSender<ProcessAudioFrame>) -> Result<Self, String> {
        let (window, process) = screen::window_of(source)
            .ok_or("App audio requires a selected window; monitor and desktop audio are not captured")?;
        let stop = Arc::new(AtomicBool::new(false));
        let ready = Arc::new(AtomicBool::new(false));
        let errors = Arc::new(Mutex::new(None));
        let (worker_stop, worker_ready, worker_errors) = (stop.clone(), ready.clone(), errors.clone());
        let owner = thread::Builder::new()
            .name("relay-selected-app-audio".into())
            .spawn(move || {
                let result = capture(window, process, &sender, &worker_stop, &worker_ready);
                worker_ready.store(false, Ordering::Release);
                if let (Err(error), false) = (result, worker_stop.load(Ordering::Acquire)) {
                    if let Ok(mut slot) = worker_errors.lock() {
                        *slot = Some(error);
                    }
                }
            })
            .map_err(|error| format!("Start selected app audio: {error}"))?;
        Ok(Self { stop, ready, errors, owner: Some(owner) })
    }
    pub fn is_active(&self) -> bool {
        self.ready.load(Ordering::Acquire) && !self.stop.load(Ordering::Acquire)
    }
    pub fn take_error(&self) -> Option<String> {
        self.errors.lock().ok()?.take()
    }
    pub fn cancel(&self) {
        self.stop.store(true, Ordering::Release);
        self.ready.store(false, Ordering::Release);
    }
}
impl Drop for ProcessAudioSession {
    fn drop(&mut self) {
        self.cancel();
        self.owner.take();
    }
}

/// Is `process` this app or one it started? Browsers and many games play from
/// a process of their own.
fn belongs(process: u32, app: u32) -> bool {
    let mut at = process;
    for _ in 0..32 {
        if at == app {
            return true;
        }
        let Some(parent) = std::fs::read_to_string(format!("/proc/{at}/stat")).ok()
            .and_then(|stat| stat.rsplit_once(')')?.1.split_ascii_whitespace().nth(1)?.parse().ok())
        else {
            return false;
        };
        if parent <= 1 {
            return false;
        }
        at = parent;
    }
    false
}

/// One 20 ms piece, both ears.
const PIECE: usize = 1920;
const LONGEST: usize = PIECE * 5;

struct Listener {
    stream: Rc<RefCell<Stream>>,
    samples: VecDeque<i16>,
}

fn turn(mainloop: &mut Mainloop) -> Result<(), String> {
    match mainloop.iterate(false) {
        IterateResult::Success(_) => Ok(()),
        _ => Err("The sound server ended.".into()),
    }
}

/// What the app plays now: the number of each of its streams, and the device
/// whose monitor carries it.
type Playing = Rc<RefCell<Option<Vec<(u32, u32)>>>>;

fn ask(context: &Context, app: u32) -> Playing {
    let answer: Playing = Rc::default();
    let given = answer.clone();
    let found = RefCell::new(Vec::new());
    context.introspect().get_sink_input_info_list(move |list| match list {
        libpulse_binding::callbacks::ListResult::Item(input) => {
            let process = input.proplist.get_str("application.process.id").and_then(|text| text.parse::<u32>().ok());
            if process.is_some_and(|process| belongs(process, app)) {
                found.borrow_mut().push((input.index, input.sink));
            }
        }
        _ => *given.borrow_mut() = Some(found.take()),
    });
    answer
}

fn listen(context: &mut Context, input: u32, sink: u32) -> Option<Listener> {
    let spec = Spec { format: Format::S16le, channels: 2, rate: 48_000 };
    let mut stream = Stream::new(context, "Relay: sound of the shared app", &spec, None)?;
    stream.set_monitor_stream(input).ok()?;
    let buffer = BufferAttr {
        maxlength: u32::MAX,
        tlength: u32::MAX,
        prebuf: u32::MAX,
        minreq: u32::MAX,
        fragsize: 48_000 * 4 / 100,
    };
    // Named by its number, a device of the server is followed when it moves.
    let _ = sink;
    stream.connect_record(None, Some(&buffer), FlagSet::ADJUST_LATENCY | FlagSet::DONT_INHIBIT_AUTO_SUSPEND).ok()?;
    Some(Listener { stream: Rc::new(RefCell::new(stream)), samples: VecDeque::new() })
}

fn read(listener: &mut Listener) -> bool {
    let mut stream = listener.stream.borrow_mut();
    match stream.get_state() {
        State::Ready => {}
        State::Failed | State::Terminated => return false,
        _ => return true,
    }
    loop {
        match stream.peek() {
            Ok(PeekResult::Data(bytes)) => {
                listener.samples.extend(bytes.chunks_exact(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])));
            }
            Ok(PeekResult::Hole(bytes)) => listener.samples.extend(std::iter::repeat_n(0, bytes / 2)),
            Ok(PeekResult::Empty) => break,
            Err(_) => return false,
        }
        let _ = stream.discard();
    }
    let excess = listener.samples.len().saturating_sub(LONGEST);
    listener.samples.drain(..excess - excess % 2);
    true
}

const SILENT: &str = "The sound of the selected app is not available: Relay cannot reach the desktop's sound server.";

fn connect(stop: &AtomicBool, patience: Duration) -> Result<Option<(Mainloop, Context)>, String> {
    let mut mainloop = Mainloop::new().ok_or(SILENT)?;
    let mut context = Context::new(&mainloop, "Relay").ok_or(SILENT)?;
    context.connect(None, ContextFlags::NOAUTOSPAWN, None).map_err(|_| SILENT)?;
    let deadline = Instant::now() + patience;
    while context.get_state() != ContextState::Ready {
        if stop.load(Ordering::Acquire) {
            return Ok(None);
        }
        if matches!(context.get_state(), ContextState::Failed | ContextState::Terminated) || Instant::now() > deadline {
            return Err(SILENT.into());
        }
        turn(&mut mainloop)?;
        thread::sleep(Duration::from_millis(5));
    }
    Ok(Some((mainloop, context)))
}

/// The apps that have a sound stream open now, other than Relay: the process
/// and the name of each.
pub(crate) fn playing() -> Vec<(u32, String)> {
    let Ok(Some((mut mainloop, context))) = connect(&AtomicBool::new(false), Duration::from_secs(1)) else {
        return Vec::new();
    };
    let found: Rc<RefCell<Vec<(u32, String)>>> = Rc::default();
    let done = Rc::new(std::cell::Cell::new(false));
    context.introspect().get_sink_input_info_list({
        let (found, done) = (found.clone(), done.clone());
        move |list| match list {
            libpulse_binding::callbacks::ListResult::Item(input) => {
                let text = |name: &str| input.proplist.get_str(name).filter(|text| !text.trim().is_empty());
                let Some(process) = text("application.process.id").and_then(|text| text.parse::<u32>().ok()) else { return };
                let name = text("application.name").or_else(|| text("application.process.binary"));
                let mut found = found.borrow_mut();
                if process > 0 && !belongs(process, std::process::id()) && found.iter().all(|(known, _)| *known != process) {
                    found.push((process, name.unwrap_or_else(|| "App".into())));
                }
            }
            _ => done.set(true),
        }
    });
    let deadline = Instant::now() + Duration::from_secs(1);
    while !done.get() && Instant::now() < deadline && turn(&mut mainloop).is_ok() {
        thread::sleep(Duration::from_millis(3));
    }
    found.take()
}

fn capture(
    window: u32,
    process: u32,
    sender: &SyncSender<ProcessAudioFrame>,
    stop: &AtomicBool,
    ready: &AtomicBool,
) -> Result<(), String> {
    let Some((mut mainloop, mut context)) = connect(stop, Duration::from_secs(5))? else {
        return Ok(());
    };
    ready.store(true, Ordering::Release);
    let mut listeners: HashMap<u32, Listener> = HashMap::new();
    let mut asked: Option<Playing> = None;
    let mut looked: Option<Instant> = None;
    let began = Instant::now();
    let mut sent = 0u64;
    while !stop.load(Ordering::Acquire) {
        turn(&mut mainloop)?;
        if context.get_state() != ContextState::Ready {
            return Err(SILENT.into());
        }
        // A game starts and ends its streams as it likes.
        if asked.is_none() && looked.is_none_or(|at| at.elapsed() > Duration::from_millis(500)) {
            looked = Some(Instant::now());
            if !screen::still_owned(window, process) {
                return Err("The selected audio app window closed".into());
            }
            asked = Some(ask(&context, process));
        }
        let answer = asked.as_ref().and_then(|answer| answer.borrow_mut().take());
        if let Some(playing) = answer {
            asked = None;
            let now: HashSet<u32> = playing.iter().map(|(input, _)| *input).collect();
            listeners.retain(|input, _| now.contains(input));
            for (input, sink) in playing {
                if !listeners.contains_key(&input) && listeners.len() < 16 {
                    if let Some(listener) = listen(&mut context, input, sink) {
                        listeners.insert(input, listener);
                    }
                }
            }
        }
        listeners.retain(|_, listener| read(listener));
        if !screen::chosen(window) {
            listeners.values_mut().for_each(|listener| listener.samples.clear());
        }
        // One piece each 20 ms, also when the app is quiet.
        while began.elapsed() >= Duration::from_millis(20 * (sent + 1)) {
            let mut mixed = vec![0i32; PIECE];
            for listener in listeners.values_mut() {
                // Half a piece is kept until the rest is there.
                if listener.samples.len() < PIECE {
                    continue;
                }
                for (place, sample) in mixed.iter_mut().zip(listener.samples.drain(..PIECE)) {
                    *place += i32::from(sample);
                }
            }
            let frame = ProcessAudioFrame {
                samples: mixed.into_iter().map(|sample| sample.clamp(i16::MIN.into(), i16::MAX.into()) as i16).collect(),
                timestamp_us: began.elapsed().as_micros() as i64,
            };
            sent += 1;
            match sender.try_send(frame) {
                Ok(()) | Err(mpsc::TrySendError::Full(_)) => {}
                Err(mpsc::TrySendError::Disconnected(_)) => return Ok(()),
            }
        }
        thread::sleep(Duration::from_millis(3));
    }
    Ok(())
}
