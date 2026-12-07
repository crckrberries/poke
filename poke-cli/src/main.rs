use std::{
    env,
    error::Error,
    fs::remove_file,
    io::{BufRead, BufReader, Write, stdin},
    net::TcpStream,
};

use clap::Parser;
use poke_client::{
    config::ClientConfig,
    creds::{self, AuthenticateError, Credentials},
};
use poke_common::{
    auth::Intent,
    comm::{ClientPacket, Query, QueryResponse},
    config::Config,
    error::walk_err,
};

use crate::arg::Cli;

mod arg;

fn main() {
    if let Err(e) = run() {
        walk_err(&*e, true, |e, first| {
            if first {
                eprintln!("{e}")
            } else {
                eprintln!("from: {e}")
            }
        });
        std::process::exit(1)
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();

    let host = ClientConfig::read_from_disk()?.and_then(|c| c.server);

    let mut stream = TcpStream::connect(format!(
        "{}:61601",
        env::var("POKE_SERVER")
            .unwrap_or_else(|_| host
                .expect("set `POKE_SERVER` or specify a server in config.toml before using"))
    ))?;

    let maybe_creds = Credentials::read_from_disk()?;

    let creds = maybe_creds.unwrap_or_else(|| {
        eprint!("username: ");
        let mut input = String::new();
        stdin().read_line(&mut input).unwrap();

        Credentials {
            username: input.trim_suffix('\n').to_owned(),
            token: None,
        }
    });

    if let Err(AuthenticateError::InvalidCredentials) =
        creds::authenticate(creds, &mut stream, Intent::Send)
    {
        eprintln!("invalid credentials; contact the server owner for help");
        return Ok(());
    };

    let outgoing_packet = match cli.command {
        arg::Commands::Send { args } => &ClientPacket::Message(args.recipients, args.message),
        arg::Commands::List => &ClientPacket::Query(Query::ListClients),
        arg::Commands::Deregister => {
            println!(
                "This will delete your account on the server, and you will have to register again. Press [ENTER] to continue."
            );
            stdin().read_line(&mut String::new())?;
            &ClientPacket::Deregister
        }
        arg::Commands::Register => return Ok(()),
    };

    stream.write_all(&postcard::to_allocvec_cobs(outgoing_packet)?)?;
    stream.flush()?;

    if let ClientPacket::Deregister = outgoing_packet {
        remove_file(Credentials::path())?;
        return Ok(());
    }

    if let ClientPacket::Query(_) = outgoing_packet {
        let res: QueryResponse =
            postcard::from_bytes_cobs(&mut BufReader::new(stream).split(0x00).next().unwrap()?)?;

        match res {
            QueryResponse::Clients(clients) => {
                println!("{}", clients.join(", "))
            }
        }
    }

    Ok(())
}
