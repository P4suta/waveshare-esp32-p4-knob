use sha2::{Digest, Sha256};

const DIGEST_CHARACTERS: usize = 16;
const BOARD_DEFAULTS: &str = "sdkconfig.defaults";
const NEWLIB_DEFAULTS: &str = "sdkconfig.defaults.newlib";
const EMULATOR_DEFAULTS: &str = "sdkconfig.defaults.emulator";
const REGISTRY_COMPONENT: &str = "espressif/esp-extconn";
const REGISTRY_RELEASE: &str = "0.4.0";
const MESSAGE_CLIENT: RegistryComponent = RegistryComponent {
    name: "espressif/mqtt",
    version: "1.1.0",
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioComponent {
    Vendored,
    Registry { version: &'static str },
}

/// A component that a framework release takes from the component registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegistryComponent {
    pub name: &'static str,
    pub version: &'static str,
}

impl RegistryComponent {
    fn entry(self) -> String {
        format!(
            "[[extra_components]]\nremote_component = {{ name = {:?}, version = {:?} }}\n\n",
            self.name, self.version
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ComponentInputs<'a> {
    pub vendored_radio: &'a str,
    pub local: &'a str,
    pub bindings: &'a str,
}

pub fn components_manifest(
    radio: RadioComponent,
    registry: &[RegistryComponent],
    inputs: &ComponentInputs<'_>,
) -> String {
    let radio = match radio {
        RadioComponent::Vendored => format!(
            "[[extra_components]]\ncomponent_dirs = [{:?}]\n\n",
            inputs.vendored_radio
        ),
        RadioComponent::Registry { version } => RegistryComponent {
            name: REGISTRY_COMPONENT,
            version,
        }
        .entry(),
    };
    let registry: String = registry.iter().map(|component| component.entry()).collect();
    format!(
        "{radio}{registry}[[extra_components]]\ncomponent_dirs = [{:?}]\nbindings_header = {:?}\n",
        inputs.local, inputs.bindings
    )
}

/// Names the manifest file after the digest of every component input.
///
/// The framework build reruns when the manifest path changes, and it tracks no component source by itself.
pub fn manifest_file_name(inputs: &[(&str, &[u8])]) -> String {
    let mut ordered = inputs.to_vec();
    ordered.sort_unstable();
    let mut digest = Sha256::new();
    for (path, content) in ordered {
        for field in [path.as_bytes(), content] {
            digest.update(u64::try_from(field.len()).unwrap_or(u64::MAX).to_le_bytes());
            digest.update(field);
        }
    }
    let digest = format!("{:x}", digest.finalize());
    let short = digest.get(..DIGEST_CHARACTERS).unwrap_or(&digest);
    format!("components-{short}.toml")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    RadioA,
    RadioB,
    Idf61,
    /// The first device variant with the settings that the emulated chip needs.
    Emulator,
}

impl Variant {
    /// The variants that produce device images.
    pub const ALL: [Self; 3] = [Self::RadioA, Self::RadioB, Self::Idf61];

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|variant| variant.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::RadioA => "radio-a",
            Self::RadioB => "radio-b",
            Self::Idf61 => "idf61",
            Self::Emulator => "emulator",
        }
    }

    pub fn framework(self) -> &'static str {
        match self {
            Self::RadioA | Self::RadioB | Self::Emulator => "v5.5.6",
            Self::Idf61 => "v6.1",
        }
    }

    pub fn radio(self) -> RadioComponent {
        match self {
            Self::RadioA | Self::Idf61 | Self::Emulator => RadioComponent::Vendored,
            Self::RadioB => RadioComponent::Registry {
                version: REGISTRY_RELEASE,
            },
        }
    }

    /// Components that left the framework tree before the variant's release.
    pub fn registry_components(self) -> &'static [RegistryComponent] {
        match self {
            Self::RadioA | Self::RadioB | Self::Emulator => &[],
            Self::Idf61 => &[MESSAGE_CLIENT],
        }
    }

    pub fn sdkconfig_defaults(self) -> &'static [&'static str] {
        match self {
            Self::RadioA | Self::RadioB => &[BOARD_DEFAULTS],
            Self::Idf61 => &[BOARD_DEFAULTS, NEWLIB_DEFAULTS],
            Self::Emulator => &[BOARD_DEFAULTS, EMULATOR_DEFAULTS],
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

pub fn missing_symbols<'a>(symbols: &[&str], required: &[&'a str]) -> Vec<&'a str> {
    required
        .iter()
        .copied()
        .filter(|name| !symbols.contains(name))
        .collect()
}

pub fn forbidden_symbol<'a>(
    symbols: impl IntoIterator<Item = &'a str>,
    forbidden: &[&str],
) -> Option<&'a str> {
    symbols
        .into_iter()
        .find(|symbol| forbidden.contains(symbol))
}
