//! The way in for an AI he has connected: its calls come in on a line, wait their turn, and are done by the window's
//! thread, between two pictures. It is open only while he has it on in Settings.

mod connect;
mod pack;
mod pictures;

use app_ai::{Helper, INSTRUCTIONS, Reply};
use app_commands::{AiProgram, App, Notice};
use app_line::for_ai::{About, Answer, Ask, hear, sign_in};
use app_line::{Door, send};
use app_render::{Gpu, Sources};
use app_ui_kit::Context;
use pictures::{Ordered, PictureMaker};
use std::collections::VecDeque;
use std::io;
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// In his folder for the app. Every version of the app has its own, so it is not copied from one to another.
pub const AI_FOLDER: &str = "claude";

/// He holds something: so long the AI waits before it is told.
const PATIENCE: Duration = Duration::from_secs(10);
/// How often it is tried again meanwhile.
const AGAIN: Duration = Duration::from_millis(100);
/// How often it is seen whether the AI still wants an answer.
const LISTEN: Duration = Duration::from_millis(500);

/// One use of a tool, and where its answer goes.
struct Call {
    ask: Ask,
    answer: Sender<Answer>,
    /// The AI has let go of it.
    gone: Arc<AtomicBool>,
    came: Instant,
}

pub(crate) struct AiLine {
    folder: PathBuf,
    /// As it was in Settings when the door was last opened or closed. `None` = not looked yet.
    is_on: Option<bool>,
    door: Option<Door>,
    calls: Receiver<Call>,
    caller: Sender<Call>,
    waiting: VecDeque<Call>,
    helper: Helper,
    pictures: PictureMaker,
    news: Receiver<Notice>,
    says: Sender<Notice>,
}

impl AiLine {
    pub fn new(folder: PathBuf) -> Self {
        let ((caller, calls), (says, news)) = (channel(), channel());
        connect::freshen(folder.clone());
        Self {
            folder,
            is_on: None,
            door: None,
            calls,
            caller,
            waiting: VecDeque::new(),
            helper: Helper::default(),
            pictures: PictureMaker::default(),
            news,
            says,
        }
    }

    /// Before each picture of the window, also when it is hidden. `gpu` = the card, `None` without one.
    pub fn look(&mut self, app: &mut App, ctx: &Context, gpu: &dyn Fn() -> Option<Gpu>) {
        self.open_or_close(app.preferences.ai_may_work, ctx);
        app.notices.extend(self.news.try_iter());
        self.waiting.extend(self.calls.try_iter());
        while let Some(call) = self.waiting.pop_front() {
            if call.gone.load(Ordering::Relaxed) {
                continue;
            }
            if let Some(call) = self.do_one(call, app, gpu) {
                self.waiting.push_front(call);
                ctx.request_repaint_after(AGAIN);
                break;
            }
            // He sees it at once.
            ctx.request_repaint();
        }
        self.helper.look_after(app);
        if let Some(later) = self.helper.next_look() {
            ctx.request_repaint_after(later);
        }
        let now = self.helper.working_on();
        if app.ai_works_on.as_deref() != now {
            app.ai_works_on = now.map(Into::into);
            ctx.request_repaint();
        }
    }

    /// Gives the call back when it must wait.
    fn do_one(&mut self, call: Call, app: &mut App, gpu: &dyn Fn() -> Option<Gpu>) -> Option<Call> {
        let tool = &call.ask.tool;
        let answer = match self.helper.call(app, tool, &call.ask.args) {
            Reply::Done(answer) => answer,
            Reply::Busy if call.came.elapsed() < PATIENCE => return Some(call),
            Reply::Busy => Answer::error(
                "He is in the middle of something with the mouse or a key. Nothing was changed. Try again in a moment.",
            ),
            Reply::Pictures(wanted) => {
                log::info!("ai: {tool}");
                let link = app.scenes.link().cloned();
                let media = crate::export::originals(app.files.pool().cloned(), link);
                let sources = Sources { fonts: app.fonts.clone(), expressions: app.expressions.clone(), media };
                let Call { answer, gone, .. } = call;
                self.pictures.make(Ordered { wanted, sources, answer, gone }, gpu);
                return None;
            }
        };
        log::info!("ai: {tool}{}", if answer.is_error { " refused" } else { "" });
        // The AI has let go of it in the meantime. What was done stands, and he can take it back.
        _ = call.answer.send(answer);
        None
    }

    fn open_or_close(&mut self, is_on: bool, ctx: &Context) {
        if self.is_on == Some(is_on) {
            return;
        }
        self.is_on = Some(is_on);
        self.door = None;
        self.waiting.clear();
        if is_on {
            let (caller, ctx) = (self.caller.clone(), ctx.clone());
            let attend = move |word: &str, line: TcpStream| attend(word, line, &caller, &ctx);
            match Door::open("ai", Some(sign_in(&self.folder)), attend) {
                Ok(door) => self.door = Some(door),
                Err(why) => log::error!("no way in for an AI: {why}"),
            }
        }
        if let Err(why) = self.about(is_on).and_then(|about| about.write(&self.folder)) {
            log::error!("an AI can not be told about the app: {why}");
        }
    }

    fn about(&self, is_on: bool) -> io::Result<About> {
        let name = connect::name_on_screen();
        let instructions = INSTRUCTIONS.replace("{app}", &name);
        Ok(About { program: std::env::current_exe()?, is_on, name, tools: app_ai::tools(), instructions })
    }

    /// He pressed Connect. It is done on the side, and he is told how it went.
    pub fn connect(&self, program: AiProgram, ctx: &Context) {
        let (folder, says, ctx) = (self.folder.clone(), self.says.clone(), ctx.clone());
        std::thread::spawn(move || {
            if let Some(notice) = connect::connect(program, &folder) {
                // Nobody listens any more: the app has closed.
                _ = says.send(notice);
                ctx.request_repaint();
            }
        });
    }
}

/// On a thread of its own for each call, until it is answered or let go of.
fn attend(word: &str, mut line: TcpStream, calls: &Sender<Call>, ctx: &Context) -> io::Result<()> {
    let ask = hear(word, &mut line)?;
    let (answer, answered) = channel();
    let gone = Arc::new(AtomicBool::new(false));
    let closed = |_| io::Error::other("the app has closed");
    calls.send(Call { ask, answer, gone: gone.clone(), came: Instant::now() }).map_err(closed)?;
    ctx.request_repaint();
    loop {
        match answered.recv_timeout(LISTEN) {
            Ok(answer) => return send(&mut line, &answer),
            Err(RecvTimeoutError::Disconnected) => return Err(io::Error::other("it was not answered")),
            Err(RecvTimeoutError::Timeout) if has_hung_up(&line)? => {
                gone.store(true, Ordering::Relaxed);
                return Ok(());
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
    }
}

/// Nothing more is said after the question, so the end of the line can only mean that.
fn has_hung_up(line: &TcpStream) -> io::Result<bool> {
    line.set_nonblocking(true)?;
    let heard = line.peek(&mut [0]);
    line.set_nonblocking(false)?;
    Ok(match heard {
        Ok(count) => count == 0,
        Err(why) => why.kind() != io::ErrorKind::WouldBlock,
    })
}
