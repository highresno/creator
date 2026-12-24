//! Runs the code. Each thread has its own engines, so nothing waits and nothing is shared; an expression that asks for
//! another one gets an engine of its own for it.

use crate::host::{self, Run};
use crate::translate::translate;
use app_project::{Address, Eval, Expression, Expressions, Fault, Value};
use rquickjs::context::EvalOptions;
use rquickjs::{Array, CatchResultExt, CaughtError, Context, Ctx, FromJs, Function, Object, Persistent, Runtime};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// What one engine may hold. Also how long a list or a text can be, and so how long one step can take.
const MEMORY: usize = 16 * 1024 * 1024;
/// How deep functions of his may call each other.
const CODE_STACK: usize = 256 * 1024;
/// Room for that and for our own code around it; more is made when there is less.
const ROOM: usize = CODE_STACK + 256 * 1024;
const MORE_ROOM: usize = 4 * 1024 * 1024;
/// Engines a thread keeps for the next picture: enough for the longest chain of values `Eval` allows. Making one takes
/// milliseconds; one that is kept takes half a megabyte, and most threads need two or three.
const KEPT: usize = 130;
/// Expressions an engine keeps ready.
const READY: usize = 500;
/// And how long they may be together. They live in the same memory.
const READY_LENGTH: usize = 200_000;
/// When the engine clears up while it runs.
const CLEAR_AT: usize = 2 * 1024 * 1024;
/// Steps after which a run may have left much behind: it is cleared up at once.
const HEAVY: u64 = 5_000;

const FILE: &str = "expression";
/// What the engine says when `MEMORY` is full.
const NO_MEMORY: &str = "out of memory";

/// The runner to give to `Eval::with_expressions`. Remembers nothing that can change an answer.
#[derive(Debug, Clone, Copy, Default)]
pub struct Scripts;

impl Expressions for Scripts {
    fn run(&self, eval: &Eval<'_>, at: &Address, code: &Expression, value: &Value, frame: f64) -> Result<Value, Fault> {
        stacker::maybe_grow(ROOM, MORE_ROOM, || {
            with_engine(|engine| engine.run(&Run::new(eval, at, &code.refs, frame), &code.source, value))
        })
    }
}

/// Every word of the language, for suggestions while he types.
pub fn words() -> Vec<String> {
    let mut words: Vec<_> = with_engine(|e| Ok(e.words.iter().cloned().collect())).unwrap_or_default();
    words.sort();
    words
}

/// Can this code be read at all? For the editor while he types; whether it works shows when it runs.
pub fn check(source: &str) -> Result<(), Fault> {
    with_engine(|engine| translate(source, &engine.words).map(|_| ()))
}

thread_local! {
    static ENGINES: RefCell<Vec<Engine>> = const { RefCell::new(Vec::new()) };
}

fn with_engine<T>(work: impl FnOnce(&mut Engine) -> Result<T, Fault>) -> Result<T, Fault> {
    let free = ENGINES.with(|all| all.borrow_mut().pop());
    let mut engine = match free {
        Some(engine) => engine,
        None => Engine::new()?,
    };
    let done = work(&mut engine);
    // Stopped in the middle of something: nobody knows what it left. The next one gets a new engine, so it gives what
    // it always gives. One that was told in between two steps that it is too much is as good as after any other error.
    if engine.broken {
        return done;
    }
    ENGINES.with(|all| {
        let mut all = all.borrow_mut();
        if all.len() < KEPT {
            all.push(engine);
        }
    });
    done
}

type Code = Persistent<Function<'static>>;

/// The order of the fields is the order they go in: the functions before what they live in.
struct Engine {
    run: Code,
    broken: bool,
    ready: HashMap<Rc<str>, Result<Code, Fault>>,
    /// How long the code in `ready` is.
    length: usize,
    words: HashSet<String>,
    context: Context,
    runtime: Runtime,
}

impl Engine {
    fn new() -> Result<Self, Fault> {
        let broken = |e: rquickjs::Error| Fault::code("engine", &e.to_string());
        let runtime = Runtime::new().map_err(broken)?;
        runtime.set_memory_limit(MEMORY);
        runtime.set_max_stack_size(CODE_STACK);
        // With all it has: what he may use of it is said in language.js (KEEP).
        let context = Context::full(&runtime).map_err(broken)?;
        let (run, words) = context.with(|ctx| {
            let made = || {
                let language: Function<'_> = ctx.eval(include_str!("language.js"))?;
                let made: Object<'_> = language.call((host::functions(&ctx)?,))?;
                let words: Vec<String> = made.get("words")?;
                let run: Function<'_> = made.get("run")?;
                Ok((Persistent::save(&ctx, run), words.into_iter().collect()))
            };
            made().catch(&ctx).map_err(|e| Fault::code("engine", &e.to_string()))
        })?;
        runtime.set_interrupt_handler(Some(Box::new(host::should_stop)));
        Ok(Self { run, broken: false, ready: HashMap::new(), length: 0, words, context, runtime })
    }

    fn run(&mut self, run: &Run<'_>, source: &str, value: &Value) -> Result<Value, Fault> {
        let code = self.code(source)?;
        let before = run.eval.work_left();
        // The engine moves this itself. Set back, a run does not notice what ran before it.
        self.runtime.set_gc_threshold(CLEAR_AT);
        let made = run.during(|| {
            self.context.with(|ctx| {
                let go = || {
                    let (go, code) = (self.run.clone().restore(&ctx)?, code.restore(&ctx)?);
                    go.call::<_, rquickjs::Value<'_>>((code, host::info(&ctx, run)?))
                };
                match go().catch(&ctx) {
                    Ok(made) => to_value(&ctx, made, value),
                    Err(error) => Err(why(run, &error)),
                }
            })
        });
        if before.saturating_sub(run.eval.work_left()) > HEAVY {
            self.runtime.run_gc();
        }
        self.broken = run.cut_off.get() || (matches!(made, Err(Fault::TooMuch)) && run.ended().is_none());
        // He may have caught it. It is still the end.
        run.ended().map_or(made, Err)
    }

    /// The code, ready to run. Read once and kept.
    fn code(&mut self, source: &str) -> Result<Code, Fault> {
        if let Some(code) = self.ready.get(source) {
            return code.clone();
        }
        let code = translate(source, &self.words).and_then(|code| {
            self.context.with(|ctx| {
                let mut options = EvalOptions::default();
                options.strict = true;
                options.filename = Some(FILE.to_owned());
                let code = ctx.eval_with_options::<Function<'_>, _>(code, options).catch(&ctx);
                code.map(|f| Persistent::save(&ctx, f)).map_err(|e| Fault::code("syntax", &message(&e)))
            })
        });
        self.length += source.len();
        if self.ready.len() >= READY || self.length > READY_LENGTH {
            self.ready.clear();
            self.length = source.len();
            self.runtime.run_gc();
        }
        self.ready.insert(source.into(), code.clone());
        code
    }
}

fn message(error: &CaughtError<'_>) -> String {
    match error {
        CaughtError::Exception(e) => e.message().unwrap_or_default(),
        CaughtError::Value(v) => v.as_string().and_then(|s| s.to_string().ok()).unwrap_or_default(),
        CaughtError::Error(e) => e.to_string(),
    }
}

/// What to tell him about an error in his code.
fn why(run: &Run<'_>, error: &CaughtError<'_>) -> Fault {
    let stack = if let CaughtError::Exception(e) = error { e.stack().unwrap_or_default() } else { String::new() };
    let line = stack.split(&format!("{FILE}:")).nth(1).and_then(|rest| rest.split(':').next()?.parse().ok());
    let message = message(error);
    match run.fault_of(&message) {
        Some(Fault::Code { what, detail, line: None }) => Fault::Code { what, detail, line },
        Some(fault) => fault,
        None if message == NO_MEMORY => Fault::TooMuch,
        None => Fault::Code { what: "code", detail: message.into(), line },
    }
}

/// The answer as the kind of value it is for. One number for a pair is both numbers.
fn to_value<'js>(ctx: &Ctx<'js>, made: rquickjs::Value<'js>, like: &Value) -> Result<Value, Fault> {
    if made.is_undefined() || made.is_null() {
        return Err(Fault::code("no_result", ""));
    }
    let text = || rquickjs::Coerced::<String>::from_js(ctx, made.clone()).map(|c| c.0);
    match like {
        Value::Number(_) | Value::Pair(_) | Value::Color(_) => numbers(&made, like),
        Value::Bool(_) => number(&made).map(|n| Value::Bool(n != 0.0)),
        Value::Choice(_) => {
            made.as_string().and_then(|s| s.to_string().ok()).map(|s| Value::choice(&s)).ok_or_else(wrong)
        }
        Value::Text(_) => text().map(|t| Value::Text(t.into())).map_err(|_| wrong()),
        Value::StyledText(old) => text().map(|t| Value::StyledText(old.with_text(&t).into())).map_err(|_| wrong()),
        _ => Err(Fault::code("not_readable", "")),
    }
}

fn wrong() -> Fault {
    Fault::code("wrong_kind", "")
}

fn numbers(made: &rquickjs::Value<'_>, like: &Value) -> Result<Value, Fault> {
    let count = like.numbers().len();
    // How see-through a colour is stays, unless the code says it.
    let color = matches!(like, Value::Color(_));
    let list = match made.as_array() {
        // Of [x, y, z] from code for three dimensions only what there is room for counts.
        Some(list) => all_numbers(list, if color { 4 } else { count })?,
        None => vec![number(made)?; if color { 3 } else { count }],
    };
    if list.len() < if color { 3 } else { count } {
        return Err(Fault::code("too_few", &count.to_string()));
    }
    Ok(like.map(|i, old| list.get(i).copied().unwrap_or(old)))
}

fn all_numbers(list: &Array<'_>, most: usize) -> Result<Vec<f64>, Fault> {
    list.iter::<rquickjs::Value<'_>>().take(most).map(|v| number(&v.map_err(|_| wrong())?)).collect()
}

fn number(made: &rquickjs::Value<'_>) -> Result<f64, Fault> {
    let number = made.as_number().or_else(|| made.as_bool().map(|b| f64::from(u8::from(b))));
    number.filter(|n| n.is_finite()).ok_or_else(|| Fault::code("not_a_number", ""))
}
