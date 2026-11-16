//! The text form of a profile, which a person edits and `knobctl` turns into the record of the device.

use crate::names::{MODIFIERS, TRIGGERS, control_name, control_usage, icon, key_name, key_usage};
use device_core::{
    binding::{Action, Hold, KnobFeel, Layer, LayerChange, Macro, Name, Page, Profile, SoftKey},
    hid::{
        Axis, Buttons, ConsumerReport, ConsumerUsage, KeyCode, KeyboardReport, Modifiers,
        PointerReport, Report,
    },
    midi::Channel,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fmt};

/// Why a text holds no profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextFault {
    /// The text isn't a profile of the text form.
    Syntax(String),
    /// The text names something that the device lacks.
    Name { kind: &'static str, name: String },
    /// The text gives a value outside the range of its field.
    Value { field: &'static str },
    /// The parts of the text build no profile, such as too many layers.
    Profile,
    /// The profile holds a MIDI binding or channel, which the text form doesn't name yet.
    Midi,
}

impl fmt::Display for TextFault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax(message) => write!(formatter, "the text is no profile: {message}"),
            Self::Name { kind, name } => write!(formatter, "unknown {kind} {name:?}"),
            Self::Value { field } => write!(formatter, "the {field} is outside its range"),
            Self::Profile => formatter.write_str("the layers, macros, and pages build no profile"),
            Self::Midi => formatter.write_str("the text form names no MIDI binding or channel yet"),
        }
    }
}

impl std::error::Error for TextFault {}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProfileText {
    name: String,
    home: String,
    #[serde(rename = "layer")]
    layers: Vec<LayerText>,
    #[serde(default, rename = "macro", skip_serializing_if = "Vec::is_empty")]
    macros: Vec<MacroText>,
    #[serde(default, rename = "page", skip_serializing_if = "Vec::is_empty")]
    pages: Vec<PageText>,
}

const fn yes() -> bool {
    true
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LayerText {
    name: String,
    icon: String,
    strokes: u8,
    #[serde(default)]
    inverted: bool,
    #[serde(default = "yes")]
    haptic: bool,
    #[serde(default)]
    temporary: bool,
    #[serde(default)]
    accelerates: bool,
    #[serde(default)]
    bindings: BTreeMap<String, ActionText>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum ActionText {
    Consumer(String),
    Keys(KeysText),
    Pointer(PointerText),
    Macro(u8),
    /// `next`, `previous`, or the name of a layer.
    Layer(String),
    Hold(HoldText),
    Host(u16),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
enum StepText {
    Consumer(String),
    Keys(KeysText),
    Pointer(PointerText),
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct KeysText {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    modifiers: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    keys: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PointerText {
    #[serde(default)]
    buttons: u8,
    #[serde(default)]
    x: i8,
    #[serde(default)]
    y: i8,
    #[serde(default)]
    wheel: i8,
    #[serde(default)]
    pan: i8,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HoldText {
    modifiers: Vec<String>,
    opens: String,
    moves: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MacroText {
    steps: Vec<StepText>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PageText {
    name: String,
    keys: Vec<SoftKeyText>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SoftKeyText {
    name: String,
    icon: String,
    action: ActionText,
}

fn unknown(kind: &'static str, name: &str) -> TextFault {
    TextFault::Name {
        kind,
        name: name.to_owned(),
    }
}

fn label(text: &str) -> Result<Name, TextFault> {
    Name::new(text).ok_or(TextFault::Value { field: "name" })
}

fn modifiers(names: &[String]) -> Result<Modifiers, TextFault> {
    let mut bits = 0;
    for name in names {
        let (_, bit) = MODIFIERS
            .iter()
            .find(|(known, _)| known == name)
            .ok_or_else(|| unknown("modifier", name))?;
        bits |= bit;
    }
    Ok(Modifiers::from_bits(bits))
}

fn key(name: &str) -> Result<KeyCode, TextFault> {
    key_usage(name)
        .and_then(KeyCode::new)
        .ok_or_else(|| unknown("key", name))
}

fn control(name: &str) -> Result<ConsumerUsage, TextFault> {
    control_usage(name)
        .and_then(ConsumerUsage::new)
        .ok_or_else(|| unknown("consumer usage", name))
}

fn keyboard(text: &KeysText) -> Result<KeyboardReport, TextFault> {
    let keys = text
        .keys
        .iter()
        .map(|name| key(name))
        .collect::<Result<Vec<_>, _>>()?;
    KeyboardReport::chord(modifiers(&text.modifiers)?, &keys)
        .ok_or(TextFault::Value { field: "keys" })
}

fn pointer(text: &PointerText) -> Result<PointerReport, TextFault> {
    Ok(PointerReport {
        buttons: Buttons::from_bits(text.buttons).ok_or(TextFault::Value { field: "buttons" })?,
        x: Axis::clamped(i32::from(text.x)),
        y: Axis::clamped(i32::from(text.y)),
        wheel: Axis::clamped(i32::from(text.wheel)),
        pan: Axis::clamped(i32::from(text.pan)),
    })
}

fn action(text: &ActionText, layers: &[LayerText]) -> Result<Action, TextFault> {
    Ok(match text {
        ActionText::Consumer(name) => Action::Consumer(control(name)?),
        ActionText::Keys(keys) => Action::Keys(keyboard(keys)?),
        ActionText::Pointer(report) => Action::Pointer(pointer(report)?),
        ActionText::Macro(index) => Action::Macro(*index),
        ActionText::Layer(target) => Action::Layer(match target.as_str() {
            "next" => LayerChange::Next,
            "previous" => LayerChange::Previous,
            name => LayerChange::To(layer_index(layers, name)?),
        }),
        ActionText::Hold(hold) => Action::Hold(
            Hold::new(
                modifiers(&hold.modifiers)?,
                key(&hold.opens)?,
                key(&hold.moves)?,
            )
            .ok_or(TextFault::Value { field: "hold" })?,
        ),
        ActionText::Host(id) => Action::Host(*id),
    })
}

fn layer_index(layers: &[LayerText], name: &str) -> Result<u8, TextFault> {
    layers
        .iter()
        .position(|layer| layer.name == name)
        .and_then(|index| u8::try_from(index).ok())
        .ok_or_else(|| unknown("layer", name))
}

fn step(text: &StepText) -> Result<Report, TextFault> {
    Ok(match text {
        StepText::Consumer(name) => Report::Consumer(ConsumerReport::pressed(control(name)?)),
        StepText::Keys(keys) => Report::Keyboard(keyboard(keys)?),
        StepText::Pointer(report) => Report::Pointer(pointer(report)?),
    })
}

fn layer(text: &LayerText, layers: &[LayerText]) -> Result<Layer, TextFault> {
    let feel = KnobFeel::new(text.inverted, text.strokes, text.haptic)
        .ok_or(TextFault::Value { field: "strokes" })?;
    let feel = if text.accelerates {
        feel.accelerated()
    } else {
        feel
    };
    let mut built = Layer::new(label(&text.name)?)
        .with_icon(icon(&text.icon).ok_or_else(|| unknown("icon", &text.icon))?)
        .with_feel(feel);
    if text.temporary {
        built = built.temporary();
    }
    for (trigger, bound) in &text.bindings {
        let (_, trigger) = TRIGGERS
            .iter()
            .find(|(known, _)| known == trigger)
            .ok_or_else(|| unknown("trigger", trigger))?;
        built = built.bind(*trigger, action(bound, layers)?);
    }
    Ok(built)
}

/// Builds the profile that a text describes.
///
/// # Errors
///
/// Returns a fault for a text that isn't a profile, a name that the device lacks, a value outside its range, and parts that build no profile.
pub fn from_text(text: &str) -> Result<Profile, TextFault> {
    let parsed: ProfileText =
        toml::from_str(text).map_err(|error| TextFault::Syntax(error.message().to_owned()))?;
    let layers = parsed
        .layers
        .iter()
        .map(|text| layer(text, &parsed.layers))
        .collect::<Result<Vec<_>, _>>()?;
    let macros = parsed
        .macros
        .iter()
        .map(|text| {
            let presses = text.steps.iter().map(step).collect::<Result<Vec<_>, _>>()?;
            Macro::new(&presses).ok_or(TextFault::Value { field: "macro" })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let pages = parsed
        .pages
        .iter()
        .map(|page| {
            let keys = page
                .keys
                .iter()
                .map(|soft| {
                    Ok(SoftKey::new(
                        label(&soft.name)?,
                        icon(&soft.icon).ok_or_else(|| unknown("icon", &soft.icon))?,
                        action(&soft.action, &parsed.layers)?,
                    ))
                })
                .collect::<Result<Vec<_>, TextFault>>()?;
            Page::new(label(&page.name)?, &keys).ok_or(TextFault::Value { field: "page" })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let home = layer_index(&parsed.layers, &parsed.home)?;
    let profile = Profile::new(label(&parsed.name)?, &layers, &macros, home)
        .map_err(|_| TextFault::Profile)?;
    if pages.is_empty() {
        Ok(profile)
    } else {
        profile.with_pages(&pages).map_err(|_| TextFault::Profile)
    }
}

fn modifier_names(modifiers: Modifiers) -> Vec<String> {
    MODIFIERS
        .iter()
        .filter(|(_, bit)| modifiers.bits() & bit != 0)
        .map(|(name, _)| (*name).to_owned())
        .collect()
}

fn keys_text(report: KeyboardReport) -> KeysText {
    KeysText {
        modifiers: modifier_names(report.modifiers()),
        keys: report.keys().map(|key| key_name(key.usage())).collect(),
    }
}

fn pointer_text(report: PointerReport) -> PointerText {
    PointerText {
        buttons: report.buttons.bits(),
        x: report.x.movement(),
        y: report.y.movement(),
        wheel: report.wheel.movement(),
        pan: report.pan.movement(),
    }
}

/// The text of an action, none for no action, or a fault for an action that the text form doesn't name.
fn action_text(action: Action, profile: &Profile) -> Result<Option<ActionText>, TextFault> {
    Ok(Some(match action {
        Action::None => return Ok(None),
        Action::Consumer(usage) => ActionText::Consumer(control_name(usage.usage())),
        Action::Keys(report) => ActionText::Keys(keys_text(report)),
        Action::Pointer(report) => ActionText::Pointer(pointer_text(report)),
        Action::Macro(index) => ActionText::Macro(index),
        Action::Layer(LayerChange::Next) => ActionText::Layer("next".to_owned()),
        Action::Layer(LayerChange::Previous) => ActionText::Layer("previous".to_owned()),
        Action::Layer(LayerChange::To(index)) => ActionText::Layer(
            profile
                .layer(index)
                .ok_or(TextFault::Profile)?
                .name()
                .as_str()
                .to_owned(),
        ),
        Action::Hold(hold) => ActionText::Hold(HoldText {
            modifiers: modifier_names(hold.modifiers()),
            opens: key_name(hold.opens().usage()),
            moves: key_name(hold.moves().usage()),
        }),
        Action::Host(id) => ActionText::Host(id),
        Action::Midi(_) => return Err(TextFault::Midi),
    }))
}

fn step_text(report: Report) -> StepText {
    match report {
        Report::Consumer(report) => StepText::Consumer(
            report
                .usage()
                .map_or_else(|| "0x0".to_owned(), |usage| control_name(usage.usage())),
        ),
        Report::Keyboard(report) => StepText::Keys(keys_text(report)),
        Report::Pointer(report) => StepText::Pointer(pointer_text(report)),
    }
}

/// Writes the text form of a profile.
///
/// # Errors
///
/// Returns a fault when a layer change names a layer that the profile lacks.
pub fn to_text(profile: &Profile) -> Result<String, TextFault> {
    let layers = (0..profile.layer_count())
        .filter_map(|index| profile.layer(index))
        .map(|layer| {
            if layer.channel() != Channel::FIRST {
                return Err(TextFault::Midi);
            }
            let feel = layer.feel();
            let mut bindings = BTreeMap::new();
            for (name, trigger) in TRIGGERS {
                if let Some(action) = action_text(layer.action(trigger), profile)? {
                    bindings.insert(name.to_owned(), action);
                }
            }
            Ok(LayerText {
                name: layer.name().as_str().to_owned(),
                icon: layer.icon().name().to_owned(),
                strokes: feel.strokes_per_step(),
                inverted: feel.inverted(),
                haptic: feel.haptic(),
                temporary: layer.is_temporary(),
                accelerates: feel.accelerates(),
                bindings,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let home = layers
        .get(usize::from(profile.home()))
        .map(|layer| layer.name.clone())
        .ok_or(TextFault::Profile)?;
    let text = ProfileText {
        name: profile.name().as_str().to_owned(),
        home,
        layers,
        macros: (0..profile.macro_count())
            .filter_map(|index| profile.macro_at(index))
            .map(|steps| MacroText {
                steps: steps.presses().map(step_text).collect(),
            })
            .collect(),
        pages: (0..profile.page_count())
            .filter_map(|index| profile.page(index))
            .map(|page| {
                let mut keys = Vec::new();
                for soft in (0..page.key_count()).filter_map(|index| page.key(index)) {
                    if let Some(action) = action_text(soft.action(), profile)? {
                        keys.push(SoftKeyText {
                            name: soft.name().as_str().to_owned(),
                            icon: soft.icon().name().to_owned(),
                            action,
                        });
                    }
                }
                Ok(PageText {
                    name: page.name().as_str().to_owned(),
                    keys,
                })
            })
            .collect::<Result<_, TextFault>>()?,
    };
    toml::to_string(&text).map_err(|error| TextFault::Syntax(error.to_string()))
}
