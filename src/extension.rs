//! What Xmip adds to a BPMN element, in the extension elements BPMN keeps
//! for it (`bpmn:extensionElements`), so every other BPMN tool opens the
//! design and keeps them as written:
//!
//! ```xml
//! <bpmn:process id="OrderApproval" isExecutable="true">
//!   <bpmn:startEvent id="Received">
//!     <bpmn:extensionElements>
//!       <xmip:correlate correlation="Order"/>
//!     </bpmn:extensionElements>
//!   </bpmn:startEvent>
//!   <bpmn:serviceTask id="Check">
//!     <bpmn:extensionElements>
//!       <xmip:call module="orders" unit="Check">
//!         <xmip:setting name="level" value="2"/>
//!       </xmip:call>
//!     </bpmn:extensionElements>
//!   </bpmn:serviceTask>
//! ```
//!
//! `xmip:debatch` names the splitting unit as `xmip:call` names any, and
//! `xmip:batch most="100" within="PT5M"` makes a receive task collect.
//! `xmip:correlate correlation="…"` on a start event, a receive task or a message
//! catch event names the Correlation the step takes its Message by:
//! the start initializes it, a later step follows it. The owner,
//! 2026-10-22: *Correlations should be definable, like in `BizTalk`*, and
//! *As long as the correlation sets are cluster wide*: a set's keys are
//! declared once, in the cluster's `[[correlations]]`, never in a
//! design, so every Work Process following it agrees on them.

use assign::{Assignment, AssignmentValue};
use expression::{Computed, MESSAGE, Name, Operand, Value, context_key};
use process::Refusal;
use process::program::{Call, Due};
use xcore::ScalarValue;

use crate::document::Element;
use crate::schema::MODEL;
use crate::timer;

/// Xmip's namespace for what it adds: a name, never fetched.
pub const XMIP: &str = "urn:xmip:process:1";

/// The language a condition is written in: Xmip's expression language.
pub const EXPRESSION: &str = "urn:xmip:expression";

/// The extension of `element` named `name`, where it has one.
#[must_use]
pub fn extension<'a>(element: &'a Element, name: &str) -> Option<&'a Element> {
    element.child(MODEL, "extensionElements")?.child(XMIP, name)
}

/// The Correlation `element` takes its Message by, as the cluster's
/// `[[correlations]]` names it, where it names one.
///
/// # Errors
/// Its `xmip:correlate` names no Correlation.
pub fn correlation(element: &Element) -> Result<Option<String>, Refusal> {
    let Some(correlate) = extension(element, "correlate") else {
        return Ok(None);
    };
    correlate
        .attribute("correlation")
        .filter(|named| !named.trim().is_empty())
        .map(|named| Some(named.to_string()))
        .ok_or_else(|| Refusal::new(element.label(), "its xmip:correlate names no Correlation"))
}

/// The unit `called` names: `xmip:call` or `xmip:debatch`.
///
/// # Errors
/// It names no module or no unit.
pub fn call(at: &Element, called: &Element) -> Result<Call, Refusal> {
    let named = |what: &str| {
        called
            .attribute(what)
            .filter(|value| !value.trim().is_empty())
            .map(str::to_string)
            .ok_or_else(|| {
                Refusal::new(
                    at.label(),
                    format!("its xmip:{} names no {what}", called.name),
                )
            })
    };
    let settings = called
        .children_named(XMIP, "setting")
        .map(|setting| {
            let name = setting.attribute("name").unwrap_or_default().to_string();
            let value = literal(setting.attribute("value").unwrap_or_default());
            (name, value)
        })
        .collect();
    Ok(Call {
        module: named("module")?,
        unit: named("unit")?,
        settings,
    })
}

/// A setting's value as its spelling says: a whole number, a truth, or
/// text.
fn literal(text: &str) -> Value {
    if let Ok(number) = text.parse::<i64>() {
        return Value::Integer(number);
    }
    match text {
        "true" => Value::Boolean(true),
        "false" => Value::Boolean(false),
        _ => Value::Text(text.to_string()),
    }
}

/// A receive task's batch: how many, and within how long.
///
/// # Errors
/// `most` is not a whole number above none, or `within` is no duration.
pub fn batch(at: &Element, batch: &Element) -> Result<(u32, Option<Due>), Refusal> {
    let most = batch
        .attribute("most")
        .and_then(|most| most.parse::<u32>().ok())
        .filter(|most| *most > 0)
        .ok_or_else(|| Refusal::new(at.label(), "its xmip:batch gives no 'most' above 0"))?;
    let within = batch
        .attribute("within")
        .map(|within| timer::duration(at, within))
        .transpose()?;
    Ok((most, within))
}

/// The assignments of `task`'s data output associations, in order, as
/// [`assigned`] reads each.
///
/// # Errors
/// As [`assigned`].
pub fn assignments(task: &Element) -> Result<Vec<Assignment>, Refusal> {
    let mut assignments = Vec::new();
    for association in task.children_named(MODEL, "dataOutputAssociation") {
        assignments.extend(assigned(task, association)?);
    }
    Ok(assignments)
}

/// The assignments of `association`, one data output of the task `at`:
/// each `to` a property of the Message the task makes, `message.Status`,
/// each `from` a value in Xmip's expression language.
///
/// # Errors
/// As [`computed`], a `from` that is no value, or a `to` that is no
/// property of a Message: what the incoming stream had is never set.
pub fn assigned(at: &Element, association: &Element) -> Result<Vec<Assignment>, Refusal> {
    let refused = |why: String| Refusal::new(at.label(), why);
    computed(at, association)?
        .into_iter()
        .map(|(from, to)| {
            let to = Name::parse(&to)
                .map_err(|why| refused(format!("an assignment's to is no name: {why}")))?;
            if to.root() != MESSAGE {
                return Err(refused(format!(
                    "it assigns {to}; a task sets {MESSAGE}.<name>, or a data object of its own"
                )));
            }
            let target_key = context_key(&to)
                .map_err(|why| refused(format!("it assigns {to}: {why}")))?
                .into();
            let value = source(&from)
                .map_err(|why| refused(format!("it assigns {to} from a value that {why}")))?;
            Ok(Assignment { target_key, value })
        })
        .collect()
}

/// What each assignment of `association` computes its value from: its
/// `from`, a value in Xmip's expression language, and its `to`, empty where
/// it names none (ADR-0066, amendment 2026-11-25).
///
/// # Errors
/// An assignment with no `from`, or a `from` written in another language.
pub fn computed(at: &Element, association: &Element) -> Result<Vec<(String, String)>, Refusal> {
    association
        .children_named(MODEL, "assignment")
        .map(|assignment| {
            let Some(from) = assignment.child(MODEL, "from") else {
                return Err(Refusal::new(at.label(), "an assignment of its has no from"));
            };
            if let Some(language) = from.attribute("language")
                && language != EXPRESSION
            {
                let why = format!("a value of its is in '{language}'; Xmip reads '{EXPRESSION}'");
                return Err(Refusal::new(at.label(), why));
            }
            let to = assignment
                .child(MODEL, "to")
                .map_or_default(|to| to.text.trim().to_string());
            Ok((from.text.trim().to_string(), to))
        })
        .collect()
}

/// What an assignment's `from` is: a literal, a property of the Message
/// Context copied as it is, or a value the Work Process computes.
fn source(from: &str) -> Result<AssignmentValue, String> {
    let computed = Computed::parse(from).map_err(|why| why.to_string())?;
    Ok(match computed.operand() {
        Operand::Literal(value) => AssignmentValue::Literal(match value {
            Value::Text(text) => ScalarValue::Text(text.clone().into()),
            Value::Integer(number) => ScalarValue::Integer(*number),
            Value::Decimal(number) => ScalarValue::Decimal(number.get()),
            Value::Boolean(flag) => ScalarValue::Bool(*flag),
        }),
        Operand::Name(name) => match context_key(name) {
            Ok(key) => AssignmentValue::Context(key),
            Err(_) => AssignmentValue::Computed(from.to_string()),
        },
        _ => AssignmentValue::Computed(from.to_string()),
    })
}

/// A sequence flow's condition, in Xmip's expression language, compiled to
/// check it.
///
/// # Errors
/// It names another language, or does not compile.
pub fn condition(flow: &Element) -> Result<Option<String>, Refusal> {
    let Some(expression) = flow.child(MODEL, "conditionExpression") else {
        return Ok(None);
    };
    if let Some(language) = expression.attribute("language")
        && language != EXPRESSION
    {
        return Err(Refusal::new(
            flow.label(),
            format!("its condition is written in '{language}'; Xmip reads '{EXPRESSION}'"),
        ));
    }
    let text = expression.text.trim();
    expression::Expression::parse(text)
        .map(|_| Some(text.to_string()))
        .map_err(|why| Refusal::new(flow.label(), format!("its condition {why}")))
}
