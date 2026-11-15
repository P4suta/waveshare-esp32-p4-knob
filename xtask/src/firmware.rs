const BOARD_DEFAULTS: &str = "sdkconfig.defaults";
const NEWLIB_DEFAULTS: &str = "sdkconfig.defaults.newlib";
const REGISTRY_COMPONENT: &str = "espressif/esp-extconn";
const REGISTRY_RELEASE: &str = "0.4.0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioComponent {
    Vendored,
    Registry { version: &'static str },
}

#[derive(Debug, Clone, Copy)]
pub struct ComponentInputs<'a> {
    pub vendored_radio: &'a str,
    pub local: &'a str,
    pub bindings: &'a str,
}

pub fn components_manifest(radio: RadioComponent, inputs: &ComponentInputs<'_>) -> String {
    let source = match radio {
        RadioComponent::Vendored => format!("component_dirs = [{:?}]", inputs.vendored_radio),
        RadioComponent::Registry { version } => {
            format!("remote_component = {{ name = {REGISTRY_COMPONENT:?}, version = {version:?} }}")
        }
    };
    format!(
        "[[extra_components]]\n{source}\n\n[[extra_components]]\ncomponent_dirs = [{:?}]\nbindings_header = {:?}\n",
        inputs.local, inputs.bindings
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    RadioA,
    RadioB,
    Idf61,
}

impl Variant {
    pub const ALL: [Self; 3] = [Self::RadioA, Self::RadioB, Self::Idf61];

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|variant| variant.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::RadioA => "radio-a",
            Self::RadioB => "radio-b",
            Self::Idf61 => "idf61",
        }
    }

    pub fn framework(self) -> &'static str {
        match self {
            Self::RadioA | Self::RadioB => "v5.5.6",
            Self::Idf61 => "v6.1",
        }
    }

    pub fn radio(self) -> RadioComponent {
        match self {
            Self::RadioA | Self::Idf61 => RadioComponent::Vendored,
            Self::RadioB => RadioComponent::Registry {
                version: REGISTRY_RELEASE,
            },
        }
    }

    pub fn sdkconfig_defaults(self) -> &'static [&'static str] {
        match self {
            Self::RadioA | Self::RadioB => &[BOARD_DEFAULTS],
            Self::Idf61 => &[BOARD_DEFAULTS, NEWLIB_DEFAULTS],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    All,
    One(Variant),
}

impl Selection {
    pub fn parse(name: &str) -> Option<Self> {
        if name == "all" {
            Some(Self::All)
        } else {
            Variant::parse(name).map(Self::One)
        }
    }

    pub fn variants(&self) -> &[Variant] {
        match self {
            Self::All => &Variant::ALL,
            Self::One(variant) => std::slice::from_ref(variant),
        }
    }
}

pub fn unmet_setting<'a>(
    sdkconfig: &str,
    required: &[(&'a str, &'a str)],
) -> Option<(&'a str, &'a str)> {
    required.iter().copied().find(|(key, value)| {
        !sdkconfig
            .lines()
            .filter_map(|line| line.split_once('='))
            .any(|(name, setting)| name == *key && setting == *value)
    })
}

pub fn missing_symbol<'a>(symbols: &[&str], required: &[&'a str]) -> Option<&'a str> {
    required
        .iter()
        .copied()
        .find(|name| !symbols.contains(name))
}

pub fn forbidden_symbol<'a>(
    symbols: impl IntoIterator<Item = &'a str>,
    forbidden: &[&str],
) -> Option<&'a str> {
    symbols
        .into_iter()
        .find(|symbol| forbidden.contains(symbol))
}
