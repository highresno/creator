//! Old files, one step at a time. A step turns format N into N + 1 and is never changed after it has been used.

use crate::FileError;
use serde_json::Value;

/// The format this version writes.
pub const FORMAT: u64 = 1;

type Step = fn(&mut Value) -> Result<(), FileError>;

/// `STEPS[0]` turns format 1 into 2, and so on.
const STEPS: &[Step] = &[];

/// Brings the `project` part of a file up to `FORMAT`.
pub fn upgrade(project: &mut Value, from: u64) -> Result<(), FileError> {
    run(project, from, FORMAT, STEPS)
}

fn run(project: &mut Value, from: u64, to: u64, steps: &[Step]) -> Result<(), FileError> {
    if from > to {
        return Err(FileError::TooNew { what: format!("format {from}") });
    }
    for format in from..to {
        let step = usize::try_from(format).ok().and_then(|f| f.checked_sub(1)).and_then(|i| steps.get(i));
        step.ok_or_else(|| FileError::Unreadable(format!("no way up from format {format}")))?(project)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_format_has_a_way_up() {
        assert_eq!(STEPS.len() as u64, FORMAT - 1);
    }

    #[test]
    fn steps_run_in_order_from_where_the_file_is() {
        let one: Step = |v| {
            *v = Value::from(v.as_u64().unwrap_or(0) * 10 + 1);
            Ok(())
        };
        let two: Step = |v| {
            *v = Value::from(v.as_u64().unwrap_or(0) * 10 + 2);
            Ok(())
        };
        let mut value = Value::from(0);
        run(&mut value, 1, 3, &[one, two]).unwrap();
        assert_eq!(value, Value::from(12));
        run(&mut value, 2, 3, &[one, two]).unwrap();
        assert_eq!(value, Value::from(122));
        assert!(matches!(run(&mut value, 9, 3, &[one, two]), Err(FileError::TooNew { .. })));
        assert!(run(&mut value, 0, 3, &[one, two]).is_err());
    }
}
