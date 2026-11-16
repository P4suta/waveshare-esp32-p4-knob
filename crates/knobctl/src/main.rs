use device_core::profile::{RECORD_CAPACITY, decode, encode};
use knobctl::{
    client::{Client, ClientFault, Transport, Welcome},
    text::{TextFault, from_text, to_text},
    transport::{Serial, Socket},
};
use std::{
    env, fmt, fs, io,
    path::{Path, PathBuf},
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};

const HELP: &str = "\
Usage: knobctl (--port PATH | --simulator PATH) COMMAND

Commands:
  status             print the active slot, the filled slots, and the firmware
  select SLOT        select the profile in a slot
  export SLOT [FILE] write the profile of a slot as text to a file or the output
  apply FILE SLOT    write the profile of a text file into a slot and read it back

The device starts again after an apply, and knobctl waits for it to return.";

/// How long an apply waits for the device to return after its restart.
const RETURN_WAIT: Duration = Duration::from_secs(20);

/// Why a run of the program stopped.
#[derive(Debug)]
enum Fault {
    Usage(String),
    Channel(PathBuf, io::Error),
    Client(ClientFault),
    Text(PathBuf, TextFault),
    File(PathBuf, io::Error),
    Record,
    /// The slot holds another record than the one that the apply wrote.
    Mismatch(u8),
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(problem) => write!(formatter, "{problem}\n\n{HELP}"),
            Self::Channel(path, error) => write!(formatter, "{}: {error}", path.display()),
            Self::Client(fault) => fault.fmt(formatter),
            Self::Text(path, fault) => write!(formatter, "{}: {fault}", path.display()),
            Self::File(path, error) => write!(formatter, "{}: {error}", path.display()),
            Self::Record => formatter.write_str("the device gave a record that no profile decodes"),
            Self::Mismatch(slot) => write!(
                formatter,
                "slot {slot} holds another profile after the write"
            ),
        }
    }
}

impl From<ClientFault> for Fault {
    fn from(fault: ClientFault) -> Self {
        Self::Client(fault)
    }
}

/// The channel that the arguments name.
#[derive(Debug, Clone)]
enum Channel {
    Port(PathBuf),
    Simulator(PathBuf),
}

/// An open channel.
enum Opened {
    Port(Serial),
    Simulator(Socket),
}

impl Channel {
    fn open(&self) -> Result<Opened, Fault> {
        match self {
            Self::Port(path) => Serial::open(path)
                .map(Opened::Port)
                .map_err(|error| Fault::Channel(path.clone(), error)),
            Self::Simulator(path) => Socket::connect(path)
                .map(Opened::Simulator)
                .map_err(|error| Fault::Channel(path.clone(), error)),
        }
    }
}

impl Transport for Opened {
    fn send(&mut self, bytes: &[u8]) -> io::Result<()> {
        match self {
            Self::Port(serial) => serial.send(bytes),
            Self::Simulator(socket) => socket.send(bytes),
        }
    }

    fn receive(&mut self, buffer: &mut [u8], wait: Duration) -> io::Result<usize> {
        match self {
            Self::Port(serial) => serial.receive(buffer, wait),
            Self::Simulator(socket) => socket.receive(buffer, wait),
        }
    }
}

fn slot(text: Option<&str>) -> Result<u8, Fault> {
    text.and_then(|text| text.parse().ok())
        .ok_or_else(|| Fault::Usage("name a slot from 0 to 3".to_owned()))
}

fn print_welcome(welcome: &Welcome) {
    let filled: Vec<String> = welcome
        .filled
        .iter()
        .enumerate()
        .filter(|(_, full)| **full)
        .map(|(index, _)| index.to_string())
        .collect();
    println!(
        "firmware {}, active slot {}, filled slots {}",
        welcome.firmware,
        welcome.active,
        filled.join(" ")
    );
}

/// Opens the channel again until the device greets, after its restart.
fn returned(channel: &Channel) -> Result<Client<Opened>, Fault> {
    let deadline = Instant::now() + RETURN_WAIT;
    loop {
        thread::sleep(Duration::from_millis(500));
        if let Ok(transport) = channel.open() {
            let mut client = Client::new(transport);
            if client.hello().is_ok() {
                return Ok(client);
            }
        }
        if Instant::now() >= deadline {
            return Err(Fault::Client(ClientFault::Silent));
        }
    }
}

fn run(arguments: &[String]) -> Result<(), Fault> {
    let (channel, rest) = match arguments {
        [option, path, rest @ ..] if option == "--port" => {
            (Channel::Port(PathBuf::from(path)), rest)
        }
        [option, path, rest @ ..] if option == "--simulator" => {
            (Channel::Simulator(PathBuf::from(path)), rest)
        }
        [help] if help == "--help" || help == "-h" => {
            println!("{HELP}");
            return Ok(());
        }
        _ => {
            return Err(Fault::Usage(
                "name the channel with --port or --simulator".to_owned(),
            ));
        }
    };
    let mut client = Client::new(channel.open()?);
    let command: Vec<&str> = rest.iter().map(String::as_str).collect();
    match command.as_slice() {
        ["status"] => print_welcome(&client.hello()?),
        ["select", index] => {
            client.select(slot(Some(index))?)?;
            print_welcome(&client.hello()?);
        }
        ["export", index, file @ ..] => {
            let record = client.read(slot(Some(index))?)?;
            let profile = decode(&record).map_err(|_| Fault::Record)?;
            let text = to_text(&profile).map_err(|fault| Fault::Text(PathBuf::new(), fault))?;
            match file {
                [] => print!("{text}"),
                [file] => {
                    fs::write(file, text)
                        .map_err(|error| Fault::File(PathBuf::from(file), error))?;
                }
                _ => return Err(Fault::Usage("export takes one file at most".to_owned())),
            }
        }
        ["apply", file, index] => {
            let path = Path::new(file);
            let text =
                fs::read_to_string(path).map_err(|error| Fault::File(path.to_owned(), error))?;
            let profile = from_text(&text).map_err(|fault| Fault::Text(path.to_owned(), fault))?;
            let mut record = vec![0; RECORD_CAPACITY];
            let length = encode(&profile, &mut record).map_err(|_| Fault::Record)?;
            record.truncate(length);
            let index = slot(Some(index))?;
            client.write(index, &record)?;
            drop(client);
            println!("slot {index} took the profile, and the device starts again");
            let mut client = returned(&channel)?;
            if client.read(index)? != record {
                return Err(Fault::Mismatch(index));
            }
            print_welcome(&client.hello()?);
        }
        _ => return Err(Fault::Usage("name one command".to_owned())),
    }
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(fault) => {
            eprintln!("error: {fault}");
            ExitCode::FAILURE
        }
    }
}
